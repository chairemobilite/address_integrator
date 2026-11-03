//! Download the OpenStreetMap streets from Overpass and store them in the OSM streets table,
//! without any terminal output so both the import CLI and the API server can use it.

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;
use shared::config;
use shared::types::openstreetmap_streets::DbOpenStreetMapStreetRecord;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use std::time::Duration;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{
    get_localized_tags_table, get_schema, get_streets_table,
};
use crate::db::openstreetmap::municipality_polygon::{
    build_streets_query_by_polygons, keep_streets_in_municipality, municipality_outer_rings,
};
use crate::db::openstreetmap::osm_api::fetch_streets_in_bounds;

/// Required by overpass-api.de since ~Apr 2026: scripts must identify themselves with a
/// non-stock User-Agent (<https://github.com/drolbr/Overpass-API/issues/791>).
pub const OVERPASS_USER_AGENT: &str = concat!(
    "address_integrator/",
    env!("CARGO_PKG_VERSION"),
    " (Quebec OSM streets/addresses import; open-source research tool)"
);

/// Overpass API URL, from the `OVERPASS_API_URL` environment variable or overpass-api.de
fn overpass_api_url() -> String {
    config::get_env_value(
        "OVERPASS_API_URL",
        "https://overpass-api.de/api/interpreter",
    )
}

/// Overpass request timeout and insert batch size used by `replace_osm_streets`
const REPLACE_TIMEOUT_SECONDS: u64 = 120;
const REPLACE_BATCH_SIZE: usize = 1000;

/// A named OSM street way with its localized tags
pub struct OsmStreet {
    pub record: DbOpenStreetMapStreetRecord,
    /// (language, tag, value), e.g. ("fr", "name", "Rue Principale") for `name:fr`
    pub localized_tags: Vec<(String, String, String)>,
    /// WKT LineString of the way (Overpass `out geom`), None without at least 2 points
    pub wkt: Option<String>,
    /// Traffic direction, see `way_direction`
    pub oneway: i16,
}

/// Create an HTTP client identified with `OVERPASS_USER_AGENT`
pub fn overpass_client(timeout_seconds: u64) -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_seconds))
        .user_agent(OVERPASS_USER_AGENT)
        .build()
        .context("Failed to create HTTP client")
}

/// Send an Overpass query and return the response body. The query is posted, since the polygons of
/// large municipalities make it too long for a URL.
pub async fn fetch_overpass(client: &Client, query: &str) -> Result<String> {
    let body = format!(
        "data={}",
        url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>()
    );
    tracing::info!("Overpass request to {}: {query}", overpass_api_url());
    let mut attempt = 1;
    loop {
        let result = client
            .post(overpass_api_url())
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(body.clone())
            .send()
            .await;
        let retryable = match &result {
            Ok(response) => is_retryable_status(response.status()),
            Err(error) => error.is_timeout() || error.is_connect(),
        };
        if retryable && attempt < OVERPASS_ATTEMPTS {
            let delay = OVERPASS_FIRST_RETRY_DELAY * 2u32.pow(attempt - 1);
            tracing::warn!("Overpass request failed (attempt {attempt}), retrying in {delay:?}");
            tokio::time::sleep(delay).await;
            attempt += 1;
            continue;
        }
        let response = result.context("Failed to send request to Overpass API")?;
        if !response.status().is_success() {
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "Could not read error response".to_string());
            return Err(anyhow::anyhow!(
                "Overpass API request failed: {}",
                error_body
            ));
        }
        return response
            .text()
            .await
            .context("Failed to read Overpass API response");
    }
}

/// Attempts of an Overpass request, the first included
const OVERPASS_ATTEMPTS: u32 = 3;
/// Delay before the first retry, doubled at each retry
const OVERPASS_FIRST_RETRY_DELAY: Duration = Duration::from_secs(10);

/// Overpass statuses worth a retry: too many requests, gateway timeout, server busy
fn is_retryable_status(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 502 | 503 | 504)
}

/// Parse the named ways of an Overpass JSON response
pub fn parse_streets(
    response_text: &str,
    municipality_code: Option<i32>,
) -> Result<Vec<OsmStreet>> {
    let response_json: Value = serde_json::from_str(response_text)
        .context("Failed to parse Overpass API response as JSON")?;
    let elements = response_json["elements"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("No elements found in Overpass API response"))?;
    Ok(elements
        .iter()
        .filter(|e| e["type"].as_str() == Some("way") && e["tags"]["name"].is_string())
        .map(|way| {
            let element_id = way["id"].as_i64().unwrap_or(0);
            let empty_map = serde_json::Map::new();
            let tags = way["tags"].as_object().unwrap_or(&empty_map);
            OsmStreet {
                record: create_street_record(
                    &format!("way/{}", element_id),
                    "way",
                    element_id,
                    tags,
                    municipality_code,
                ),
                localized_tags: localized_tags(tags),
                wkt: line_wkt(&way["geometry"]),
                oneway: way_direction(tags),
            }
        })
        .collect())
}

/// Traffic direction of a way: 1 one-way in the way direction, -1 one-way against it, 0 two-way
/// (`reversible` and `alternating` included). Without `oneway` tag, roundabouts and motorways are one-way,
/// as implied by OSM.
fn way_direction(tags: &serde_json::Map<String, Value>) -> i16 {
    let tag = |key: &str| tags.get(key).and_then(|v| v.as_str());
    match tag("oneway") {
        Some("yes" | "true" | "1") => 1,
        Some("-1" | "reverse") => -1,
        Some(_) => 0,
        None if matches!(tag("junction"), Some("roundabout" | "circular"))
            || matches!(tag("highway"), Some("motorway" | "motorway_link")) =>
        {
            1
        }
        None => 0,
    }
}

/// WKT LineString of the `geometry` array of an Overpass way (`[{"lat": .., "lon": ..}, ..]`)
fn line_wkt(geometry: &Value) -> Option<String> {
    let points: Vec<String> = geometry
        .as_array()?
        .iter()
        .filter_map(|p| Some(format!("{} {}", p["lon"].as_f64()?, p["lat"].as_f64()?)))
        .collect();
    (points.len() >= 2).then(|| format!("LINESTRING({})", points.join(", ")))
}

/// Tags with a 2-letter language code, like `name:fr`, `old_name:en` or `bridge:name:fr`
fn localized_tags(tags: &serde_json::Map<String, Value>) -> Vec<(String, String, String)> {
    tags.iter()
        .filter_map(|(key, value)| {
            let (tag, language) = key.rsplit_once(':')?;
            if language.len() != 2 {
                return None;
            }
            Some((
                language.to_string(),
                tag.to_string(),
                value.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// Insert (or update, by `osm_id`) the streets and their localized tags, returns the number of
/// inserted or changed streets
pub async fn insert_streets(
    transaction: &mut Transaction<'_, Postgres>,
    streets: &[OsmStreet],
    batch_size: usize,
) -> Result<usize> {
    let mut inserted = 0;
    for batch in streets.chunks(batch_size) {
        inserted += insert_streets_batch(batch, transaction).await?;
    }
    insert_localized_tags(transaction, streets, batch_size).await?;
    Ok(inserted)
}

/// Insert the localized tags of the streets, which must already be in the streets table
async fn insert_localized_tags(
    transaction: &mut Transaction<'_, Postgres>,
    streets: &[OsmStreet],
    batch_size: usize,
) -> Result<()> {
    let schema = get_schema();
    let osm_ids: Vec<&str> = streets
        .iter()
        .filter(|s| !s.localized_tags.is_empty())
        .map(|s| s.record.osm_id.as_str())
        .collect();
    if osm_ids.is_empty() {
        return Ok(());
    }
    let rows = sqlx::query(&format!(
        r#"SELECT id, osm_id FROM "{}"."{}" WHERE osm_id = ANY($1)"#,
        schema,
        get_streets_table()
    ))
    .bind(&osm_ids)
    .fetch_all(&mut **transaction)
    .await
    .context("Failed to query street IDs")?;
    let street_ids: HashMap<String, i32> = rows
        .iter()
        .map(|row| (row.get("osm_id"), row.get("id")))
        .collect();

    // (street_id, language, tag, value)
    let tags: Vec<(i32, &String, &String, &String)> = streets
        .iter()
        .filter_map(|s| Some((*street_ids.get(&s.record.osm_id)?, &s.localized_tags)))
        .flat_map(|(id, tags)| tags.iter().map(move |(l, t, v)| (id, l, t, v)))
        .collect();
    for batch in tags.chunks(batch_size) {
        let placeholders: Vec<String> = (0..batch.len())
            .map(|i| {
                format!(
                    "(${}, ${}, ${}, ${})",
                    4 * i + 1,
                    4 * i + 2,
                    4 * i + 3,
                    4 * i + 4
                )
            })
            .collect();
        let query_text = format!(
            r#"INSERT INTO "{}"."{}" (street_id, language, tag, value) VALUES {} ON CONFLICT (street_id, language, tag) DO UPDATE SET value = EXCLUDED.value"#,
            schema,
            get_localized_tags_table(),
            placeholders.join(", ")
        );
        let mut query = sqlx::query(&query_text);
        for (street_id, language, tag, value) in batch {
            query = query.bind(street_id).bind(language).bind(tag).bind(value);
        }
        query
            .execute(&mut **transaction)
            .await
            .context("Failed to insert localized tags")?;
    }
    Ok(())
}

/// Download the OSM streets of a municipality, within its boundary of our database, and replace its
/// streets (and, by the cascading foreign key, their localized tags) in one transaction. OSM addresses
/// are not modified. Returns the number of streets downloaded.
pub async fn replace_osm_streets(municipality_code: i32) -> Result<usize> {
    let client = overpass_client(REPLACE_TIMEOUT_SECONDS)?;
    let query =
        build_streets_query_by_polygons(&municipality_outer_rings(municipality_code).await?);
    let streets = parse_streets(
        &fetch_overpass(&client, &query).await?,
        Some(municipality_code),
    )?;
    let streets = keep_streets_in_municipality(streets, municipality_code).await?;

    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1"#,
        get_schema(),
        get_streets_table()
    ))
    .bind(municipality_code)
    .execute(&mut *transaction)
    .await?;
    insert_streets(&mut transaction, &streets, REPLACE_BATCH_SIZE).await?;
    transaction.commit().await?;
    Ok(streets.len())
}

/// Map bounds in degrees: west, south, east, north
pub type Bounds = [f64; 4];

/// Download the OSM streets within the bounds from the main OSM API, and replace those of each
/// municipality crossing the bounds (or moved into them) in one transaction. For when Overpass times
/// out or limits the requests; the bounds must be small enough for the OSM API (see `osm_api`).
/// Returns the number of streets downloaded per municipality.
pub async fn replace_osm_streets_in_bounds(
    municipality_codes: &[i32],
    [west, south, east, north]: Bounds,
) -> Result<Vec<(i32, usize)>> {
    let client = overpass_client(REPLACE_TIMEOUT_SECONDS)?;
    let fetched = fetch_streets_in_bounds(&client, [west, south, east, north]).await?;

    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let mut replaced = Vec::with_capacity(municipality_codes.len());
    for &municipality_code in municipality_codes {
        let streets = keep_streets_in_municipality(
            parse_streets(&fetched, Some(municipality_code))?,
            municipality_code,
        )
        .await?;
        let osm_ids: Vec<&str> = streets.iter().map(|s| s.record.osm_id.as_str()).collect();
        sqlx::query(&format!(
            r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1
               AND (ST_Intersects(geog, ST_MakeEnvelope($2, $3, $4, $5, 4326)::geography) OR osm_id = ANY($6))"#,
            get_schema(),
            get_streets_table()
        ))
        .bind(municipality_code)
        .bind(west)
        .bind(south)
        .bind(east)
        .bind(north)
        .bind(&osm_ids)
        .execute(&mut *transaction)
        .await?;
        insert_streets(&mut transaction, &streets, REPLACE_BATCH_SIZE).await?;
        replaced.push((municipality_code, streets.len()));
    }
    transaction.commit().await?;
    Ok(replaced)
}

/// Insert a batch of streets records
async fn insert_streets_batch(
    streets: &[OsmStreet],
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    let schema = get_schema();
    let table_name = get_streets_table();
    if streets.is_empty() {
        return Ok(0);
    }

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder
        .push_str(" (osm_id, element_type, element_id, municipality_code, highway, name, name_left, name_right, ");
    query_builder
        .push_str("int_name, loc_name, nat_name, official_name, old_name, ref_name, reg_name, ");
    query_builder.push_str(
        "short_name, sorting_name, alt_name, nickname, proposed_name, full_name, bridge_name, tunnel_name, ref, geog, oneway) VALUES ",
    );

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..streets.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ST_GeomFromText(${}, 4326), ${})",
            param_index,
            param_index + 1,
            param_index + 2,
            param_index + 3,
            param_index + 4,
            param_index + 5,
            param_index + 6,
            param_index + 7,
            param_index + 8,
            param_index + 9,
            param_index + 10,
            param_index + 11,
            param_index + 12,
            param_index + 13,
            param_index + 14,
            param_index + 15,
            param_index + 16,
            param_index + 17,
            param_index + 18,
            param_index + 19,
            param_index + 20,
            param_index + 21,
            param_index + 22,
            param_index + 23,
            param_index + 24,
            param_index + 25,
        );
        value_placeholders.push(placeholders);
        param_index += 26;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Add on conflict clause to avoid duplicate OSM IDs
    // Only update if at least one field has changed
    query_builder.push_str(" ON CONFLICT (osm_id) DO UPDATE SET ");
    query_builder.push_str("municipality_code = EXCLUDED.municipality_code, ");
    query_builder.push_str("highway = EXCLUDED.highway, ");
    query_builder.push_str("name = EXCLUDED.name, ");
    query_builder.push_str("name_left = EXCLUDED.name_left, ");
    query_builder.push_str("name_right = EXCLUDED.name_right, ");
    query_builder.push_str("int_name = EXCLUDED.int_name, ");
    query_builder.push_str("loc_name = EXCLUDED.loc_name, ");
    query_builder.push_str("nat_name = EXCLUDED.nat_name, ");
    query_builder.push_str("official_name = EXCLUDED.official_name, ");
    query_builder.push_str("old_name = EXCLUDED.old_name, ");
    query_builder.push_str("ref_name = EXCLUDED.ref_name, ");
    query_builder.push_str("reg_name = EXCLUDED.reg_name, ");
    query_builder.push_str("short_name = EXCLUDED.short_name, ");
    query_builder.push_str("sorting_name = EXCLUDED.sorting_name, ");
    query_builder.push_str("alt_name = EXCLUDED.alt_name, ");
    query_builder.push_str("nickname = EXCLUDED.nickname, ");
    query_builder.push_str("proposed_name = EXCLUDED.proposed_name, ");
    query_builder.push_str("full_name = EXCLUDED.full_name, ");
    query_builder.push_str("bridge_name = EXCLUDED.bridge_name, ");
    query_builder.push_str("tunnel_name = EXCLUDED.tunnel_name, ");
    query_builder.push_str("ref = EXCLUDED.ref, ");
    query_builder.push_str("geog = EXCLUDED.geog, ");
    query_builder.push_str("oneway = EXCLUDED.oneway ");

    // Only update if at least one field is different
    query_builder.push_str("WHERE ");
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".municipality_code, 0) IS DISTINCT FROM COALESCE(EXCLUDED.municipality_code, 0) OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".highway, '') IS DISTINCT FROM COALESCE(EXCLUDED.highway, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name, '') IS DISTINCT FROM COALESCE(EXCLUDED.name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name_left, '') IS DISTINCT FROM COALESCE(EXCLUDED.name_left, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".name_right, '') IS DISTINCT FROM COALESCE(EXCLUDED.name_right, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".int_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.int_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".loc_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.loc_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".nat_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.nat_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!("COALESCE(\"{}\".official_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.official_name, '') OR ", table_name));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".old_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.old_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".ref_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.ref_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".reg_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.reg_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".short_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.short_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!("COALESCE(\"{}\".sorting_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.sorting_name, '') OR ", table_name));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".alt_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.alt_name, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".nickname, '') IS DISTINCT FROM COALESCE(EXCLUDED.nickname, '') OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "COALESCE(\"{}\".proposed_name, '') IS DISTINCT FROM COALESCE(EXCLUDED.proposed_name, '') OR ",
        table_name
    ));
    for column in ["full_name", "bridge_name", "tunnel_name", "ref"] {
        query_builder.push_str(&format!(
            "\"{table_name}\".{column} IS DISTINCT FROM EXCLUDED.{column} OR "
        ));
    }
    query_builder.push_str(&format!(
        "\"{}\".geog IS DISTINCT FROM EXCLUDED.geog OR ",
        table_name
    ));
    query_builder.push_str(&format!(
        "\"{}\".oneway IS DISTINCT FROM EXCLUDED.oneway",
        table_name
    ));

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for street in streets {
        let record = &street.record;
        query = query
            .bind(&record.osm_id)
            .bind(&record.element_type)
            .bind(record.element_id)
            .bind(&record.municipality_code)
            .bind(&record.highway)
            .bind(&record.name)
            .bind(&record.name_left)
            .bind(&record.name_right)
            .bind(&record.int_name)
            .bind(&record.loc_name)
            .bind(&record.nat_name)
            .bind(&record.official_name)
            .bind(&record.old_name)
            .bind(&record.ref_name)
            .bind(&record.reg_name)
            .bind(&record.short_name)
            .bind(&record.sorting_name)
            .bind(&record.alt_name)
            .bind(&record.nickname)
            .bind(&record.proposed_name)
            .bind(&record.full_name)
            .bind(&record.bridge_name)
            .bind(&record.tunnel_name)
            .bind(&record.r#ref)
            .bind(&street.wkt)
            .bind(street.oneway);
    }

    let result = query.execute(&mut **transaction).await?;
    let inserted = result.rows_affected() as usize;

    Ok(inserted)
}

/// Create a street record from OSM data
///
fn create_street_record(
    osm_id: &str,
    element_type: &str,
    element_id: i64,
    tags: &serde_json::Map<String, Value>,
    municipality_code: Option<i32>,
) -> DbOpenStreetMapStreetRecord {
    DbOpenStreetMapStreetRecord {
        osm_id: osm_id.to_string(),
        element_type: element_type.to_string(),
        element_id,
        municipality_code,
        highway: tags
            .get("highway")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        name: tags
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        name_left: tags
            .get("name:left")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        name_right: tags
            .get("name:right")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        int_name: tags
            .get("int_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        loc_name: tags
            .get("loc_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        nat_name: tags
            .get("nat_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        official_name: tags
            .get("official_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        old_name: tags
            .get("old_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        ref_name: tags
            .get("ref_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        reg_name: tags
            .get("reg_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        short_name: tags
            .get("short_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        sorting_name: tags
            .get("sorting_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        alt_name: tags
            .get("alt_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        nickname: tags
            .get("nickname")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        proposed_name: tags
            .get("proposed:name")
            .or_else(|| tags.get("proposed_name"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        full_name: tags
            .get("full_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        bridge_name: tags
            .get("bridge:name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        tunnel_name: tags
            .get("tunnel:name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        r#ref: tags
            .get("ref")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_is_retryable_status() {
        for (status, expected) in [
            (429, true),
            (502, true),
            (503, true),
            (504, true),
            (200, false),
            (400, false),
            (500, false),
        ] {
            let status = reqwest::StatusCode::from_u16(status).unwrap();
            assert_eq!(is_retryable_status(status), expected, "{status}");
        }
    }

    #[test]
    fn test_localized_tags() {
        let cases = [
            (json!({"name": "Main Street"}), vec![]),
            (
                json!({"name:fr": "Rue Principale", "old_name:en": "Old Street"}),
                vec![
                    ("fr", "name", "Rue Principale"),
                    ("en", "old_name", "Old Street"),
                ],
            ),
            (
                json!({"bridge:name:fr": "Pont Champlain"}),
                vec![("fr", "bridge:name", "Pont Champlain")],
            ),
            // Not a language code, or not a string value
            (
                json!({"name:left": "Rue A", "addr:street": "Rue B", "name:fr": 1}),
                vec![],
            ),
        ];
        for (tags, expected) in cases {
            let mut actual = localized_tags(tags.as_object().unwrap());
            actual.sort();
            let mut expected: Vec<(String, String, String)> = expected
                .into_iter()
                .map(|(l, t, v)| (l.to_string(), t.to_string(), v.to_string()))
                .collect();
            expected.sort();
            assert_eq!(actual, expected, "tags: {}", tags);
        }
    }

    #[test]
    fn test_way_direction() {
        let cases = [
            (json!({"highway": "residential"}), 0),
            (json!({"oneway": "yes"}), 1),
            (json!({"oneway": "-1"}), -1),
            (json!({"oneway": "no", "highway": "motorway"}), 0),
            (json!({"oneway": "reversible"}), 0),
            (json!({"junction": "roundabout"}), 1),
            (json!({"highway": "motorway_link"}), 1),
        ];
        for (tags, expected) in cases {
            assert_eq!(
                way_direction(tags.as_object().unwrap()),
                expected,
                "tags: {}",
                tags
            );
        }
    }

    #[test]
    fn test_create_street_record_name_tags() {
        let tags = json!({
            "ref": "344",
            "ref_name": "Boulevard des Laurentides (Chomedey)",
            "proposed_name": "Rue B",
            "bridge:name": "Pont Pie-IX",
        });
        let record = create_street_record("way/1", "way", 1, tags.as_object().unwrap(), None);
        for (field, actual, expected) in [
            ("ref", &record.r#ref, Some("344")),
            (
                "ref_name",
                &record.ref_name,
                Some("Boulevard des Laurentides (Chomedey)"),
            ),
            ("proposed_name", &record.proposed_name, Some("Rue B")),
            ("bridge_name", &record.bridge_name, Some("Pont Pie-IX")),
            ("tunnel_name", &record.tunnel_name, None),
        ] {
            assert_eq!(actual.as_deref(), expected, "{field}");
        }
        let both = json!({"proposed:name": "Rue A", "proposed_name": "Rue B"});
        let record = create_street_record("way/1", "way", 1, both.as_object().unwrap(), None);
        assert_eq!(record.proposed_name.as_deref(), Some("Rue A"));
    }

    #[test]
    fn test_parse_streets() {
        let response = json!({"elements": [
            {"type": "way", "id": 3000000000_i64, "tags": {"name": "Rue A", "name:fr": "Rue A", "highway": "residential"}},
            {"type": "way", "id": 2, "tags": {"highway": "service"}},
            {"type": "node", "id": 3, "tags": {"name": "Rue C"}}
        ]})
        .to_string();
        let streets = parse_streets(&response, Some(66023)).unwrap();
        assert_eq!(streets.len(), 1);
        let record = &streets[0].record;
        assert_eq!(record.osm_id, "way/3000000000");
        assert_eq!(record.element_id, 3000000000);
        assert_eq!(record.municipality_code, Some(66023));
        assert_eq!(record.name.as_deref(), Some("Rue A"));
        assert_eq!(record.highway.as_deref(), Some("residential"));
        assert_eq!(streets[0].localized_tags.len(), 1);
    }

    #[test]
    fn test_line_wkt() {
        let cases = [
            (
                json!([{"lat": 45.5, "lon": -73.6}, {"lat": 45.6, "lon": -73.5}]),
                Some("LINESTRING(-73.6 45.5, -73.5 45.6)"),
            ),
            (json!([{"lat": 45.5, "lon": -73.6}]), None),
            (json!([{"lat": 45.5, "lon": -73.6}, {"lat": 45.6}]), None),
            (json!(null), None),
        ];
        for (geometry, expected) in cases {
            assert_eq!(line_wkt(&geometry).as_deref(), expected, "{}", geometry);
        }
    }

    #[test]
    fn test_parse_streets_errors() {
        for response in ["not json", r#"{"no_elements": []}"#] {
            assert!(parse_streets(response, None).is_err(), "{}", response);
        }
    }
}
