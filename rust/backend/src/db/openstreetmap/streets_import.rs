//! Download the OpenStreetMap streets from Overpass and store them in the OSM streets table,
//! without any terminal output so both the import CLI and the API server can use it.

use anyhow::{Context, Result};
use reqwest::Client;
use serde_json::Value;
use shared::config;
use sqlx::{Postgres, QueryBuilder, Row, Transaction};
use std::collections::HashMap;
use std::time::Duration;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{
    get_localized_tags_table, get_schema, get_streets_table,
};
use crate::db::openstreetmap::municipality_polygon::{
    build_streets_query_by_polygons, keep_streets_in_municipality, municipality_outer_rings,
};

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

/// Database representation of an OpenStreetMap street record
#[derive(Debug, Clone)]
pub struct DbOpenStreetMapStreetRecord {
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,

    // Municipality code
    pub municipality_code: Option<i32>,

    /// Value of each column read from an OSM tag, e.g. `name_left` for `name:left`: none for a tag missing in OSM
    pub tags: HashMap<&'static str, String>,
    /// Whether the `official_name`, `official_name:left` and `official_name:right` tags were refused because
    /// they do not agree: the street then has no official name
    pub official_names_disagree: bool,
}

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
        let text = response
            .text()
            .await
            .context("Failed to read Overpass API response")?;
        if let Some(error) = overpass_runtime_error(&text) {
            anyhow::bail!("Overpass API request failed: {error}");
        }
        return Ok(text);
    }
}

/// Error of an Overpass query stopped while running (e.g. timed out or out of memory): Overpass still
/// replies with the HTTP status 200, the error in the `remark` of a JSON response whose elements are
/// missing or incomplete. Such a response must not replace the data of a municipality.
///
/// * `response_text` - Body of the Overpass response
///
/// Returns the remark when it is a runtime error, `None` otherwise or when the response is not JSON
fn overpass_runtime_error(response_text: &str) -> Option<String> {
    /// Only the remark is read: the elements are skipped without being kept in memory
    #[derive(serde::Deserialize)]
    struct Remark {
        remark: Option<String>,
    }
    serde_json::from_str::<Remark>(response_text)
        .ok()?
        .remark
        .filter(|remark| remark.starts_with("runtime error"))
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
        r#"SELECT id, osm_id FROM "{}"."{}" WHERE osm_id IN (SELECT unnest($1::text[]))"#,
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
        let mut query = QueryBuilder::<Postgres>::new(format!(
            r#"INSERT INTO "{}"."{}" (street_id, language, tag, value) "#,
            schema,
            get_localized_tags_table()
        ));
        query.push_values(batch, |mut row, (street_id, language, tag, value)| {
            row.push_bind(*street_id)
                .push_bind(*language)
                .push_bind(*tag)
                .push_bind(*value);
        });
        query.push(" ON CONFLICT (street_id, language, tag) DO UPDATE SET value = EXCLUDED.value");
        query
            .build()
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

    let pool = get_shared_pool().await;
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

/// Replace the OSM streets of a municipality with a node within the bounds (or moved into them) by the streets
/// downloaded within the bounds from the main OSM API (see `osm_api`). The OSM API returns the ways with a node
/// within the bounds only: a stored street crossing the bounds between two of its nodes is not downloaded, and is
/// kept.
///
/// * `transaction` - Transaction of the replacement
/// * `municipality_code` - Municipality of the streets
/// * `[west, south, east, north]` - Bounds of the downloaded area
/// * `fetched` - Downloaded streets, as an Overpass response (see `streets_as_overpass`)
///
/// Returns the number of streets stored.
pub async fn replace_osm_streets_in_bounds(
    transaction: &mut Transaction<'_, Postgres>,
    municipality_code: i32,
    [west, south, east, north]: Bounds,
    fetched: &str,
) -> Result<usize> {
    let streets = keep_streets_in_municipality(
        parse_streets(fetched, Some(municipality_code))?,
        municipality_code,
    )
    .await?;
    let osm_ids: Vec<&str> = streets.iter().map(|s| s.record.osm_id.as_str()).collect();
    let deleted = sqlx::query(&format!(
        r#"DELETE FROM "{}"."{}" WHERE municipality_code = $1
           AND (osm_id IN (SELECT unnest($6::text[])) OR EXISTS (
               SELECT 1 FROM ST_DumpPoints(geog::geometry) AS node
               WHERE node.geom && ST_MakeEnvelope($2, $3, $4, $5, 4326)
           ))
           RETURNING osm_id, name"#,
        get_schema(),
        get_streets_table()
    ))
    .bind(municipality_code)
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .bind(&osm_ids)
    .fetch_all(&mut **transaction)
    .await?;
    // Expected only for a street deleted, unnamed or moved out of the municipality in OSM since it was stored
    let not_stored_again: Vec<String> = deleted
        .iter()
        .map(|row| {
            (
                row.get::<String, _>("osm_id"),
                row.get::<Option<String>, _>("name"),
            )
        })
        .filter(|(osm_id, _)| !osm_ids.contains(&osm_id.as_str()))
        .map(|(osm_id, name)| format!("{osm_id} {}", name.unwrap_or_default()))
        .collect();
    if !not_stored_again.is_empty() {
        tracing::warn!(
            "OSM streets of {municipality_code} within {west},{south},{east},{north}: {} deleted and not \
             downloaded again, among {} deleted and {} downloaded: {}",
            not_stored_again.len(),
            deleted.len(),
            streets.len(),
            not_stored_again.join("; ")
        );
    }
    insert_streets(transaction, &streets, REPLACE_BATCH_SIZE).await?;
    Ok(streets.len())
}

/// How the update of an existing OSM street detects a change of a column
#[derive(Clone, Copy)]
enum Change {
    /// Not updated: identifies the OSM element
    Key,
    /// Changed when different, a null being equal to this SQL value
    NullAs(&'static str),
    /// Changed when different, null included
    Distinct,
}

use Change::{Distinct, Key, NullAs};

/// Columns of the streets table written by the import and not read from one tag, in the order of the values of
/// `insert_streets_batch`
const STREET_COLUMNS: &[(&str, Change)] = &[
    ("osm_id", Key),
    ("element_type", Key),
    ("element_id", Key),
    ("municipality_code", NullAs("0")),
    ("official_names_disagree", Distinct),
    ("geog", Distinct),
    ("oneway", Distinct),
];

/// Tags of a street saved in the streets table: OSM key, column and how its update detects a change
const STREET_TAGS: &[(&str, &str, Change)] = &[
    ("highway", "highway", NullAs("''")),
    ("name", "name", NullAs("''")),
    ("name:left", "name_left", NullAs("''")),
    ("name:right", "name_right", NullAs("''")),
    ("int_name", "int_name", NullAs("''")),
    ("loc_name", "loc_name", NullAs("''")),
    ("nat_name", "nat_name", NullAs("''")),
    ("official_name", "official_name", NullAs("''")),
    ("old_name", "old_name", NullAs("''")),
    ("ref_name", "ref_name", NullAs("''")),
    ("reg_name", "reg_name", NullAs("''")),
    ("short_name", "short_name", NullAs("''")),
    ("sorting_name", "sorting_name", NullAs("''")),
    ("alt_name", "alt_name", NullAs("''")),
    ("nickname", "nickname", NullAs("''")),
    ("proposed:name", "proposed_name", NullAs("''")),
    ("full_name", "full_name", Distinct),
    ("bridge:name", "bridge_name", Distinct),
    ("tunnel:name", "tunnel_name", Distinct),
    // Route number, e.g. `344` for `Route 344`
    ("ref", "ref", Distinct),
    // `official_name` of each side of the way, when its sides have another discriminator
    ("official_name:left", "official_name_left", Distinct),
    ("official_name:right", "official_name_right", Distinct),
];

/// Column of the streets table with the value of an OSM tag, `None` for a tag not saved in the table
///
/// * `key` - OSM key, e.g. `name:left`
pub(crate) fn get_street_tag_column(key: &str) -> Option<&'static str> {
    STREET_TAGS
        .iter()
        .find(|(tag, ..)| *tag == key)
        .map(|&(_, column, _)| column)
}

/// Columns written by the import, in the order of the values of `insert_streets_batch`: `STREET_COLUMNS`, then
/// those of `STREET_TAGS`
fn written_columns() -> impl Iterator<Item = (&'static str, Change)> {
    let tag_columns = STREET_TAGS
        .iter()
        .map(|&(_, column, change)| (column, change));
    STREET_COLUMNS.iter().copied().chain(tag_columns)
}

/// `ON CONFLICT` clause updating an existing street of `table_name` only when a column changed
fn street_upsert_sql(table_name: &str) -> String {
    let updated: Vec<(&str, Change)> = written_columns()
        .filter(|(_, change)| !matches!(change, Key))
        .collect();
    let set: Vec<String> = updated
        .iter()
        .map(|(column, _)| format!("{column} = EXCLUDED.{column}"))
        .collect();
    let changed: Vec<String> = updated
        .iter()
        .map(|(column, change)| match change {
            NullAs(null) => format!(
                "COALESCE(\"{table_name}\".{column}, {null}) IS DISTINCT FROM COALESCE(EXCLUDED.{column}, {null})"
            ),
            _ => format!("\"{table_name}\".{column} IS DISTINCT FROM EXCLUDED.{column}"),
        })
        .collect();
    format!(
        " ON CONFLICT (osm_id) DO UPDATE SET {} WHERE {}",
        set.join(", "),
        changed.join(" OR ")
    )
}

/// Insert a batch of streets records, or update the existing ones that changed
async fn insert_streets_batch(
    streets: &[OsmStreet],
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if streets.is_empty() {
        return Ok(0);
    }
    let table_name = get_streets_table();
    let columns: Vec<&str> = written_columns().map(|(column, _)| column).collect();
    let mut query = QueryBuilder::<Postgres>::new(format!(
        r#"INSERT INTO "{}"."{}" ({}) "#,
        get_schema(),
        table_name,
        columns.join(", ")
    ));
    query.push_values(streets, |mut row, street| {
        let record = &street.record;
        row.push_bind(&record.osm_id)
            .push_bind(&record.element_type)
            .push_bind(record.element_id)
            .push_bind(record.municipality_code)
            .push_bind(record.official_names_disagree)
            .push("ST_GeomFromText(")
            .push_bind_unseparated(&street.wkt)
            .push_unseparated(", 4326)")
            .push_bind(street.oneway);
        for (_, column, _) in STREET_TAGS {
            row.push_bind(record.tags.get(column));
        }
    });
    query.push(street_upsert_sql(table_name));
    let result = query.build().execute(&mut **transaction).await?;
    Ok(result.rows_affected() as usize)
}

/// `official_name` of a street and of its left and right sides, from the values of its `official_name`,
/// `official_name:left` and `official_name:right` tags. A street with an official name per side has the three
/// tags, `official_name` being both names as a `;` list, left side first, for the data consumers not reading
/// the side tags (see Methodology-StreetNames.md): the list is not a name of the street. With only some of
/// these tags, or tags that do not agree, the street has no official name: it differs from the RQRR until the
/// three tags are in OSM.
pub(super) fn get_official_names(
    official_name: Option<&str>,
    left: Option<&str>,
    right: Option<&str>,
) -> [Option<String>; 3] {
    let own = |name: &str| Some(name.to_string());
    match (official_name, left, right) {
        (Some(names), Some(left), Some(right)) if names == format!("{left};{right}") => {
            [None, own(left), own(right)]
        }
        (Some(name), None, None) if !name.contains(';') => [own(name), None, None],
        _ => [None, None, None],
    }
}

/// Create a street record from OSM data
fn create_street_record(
    osm_id: &str,
    element_type: &str,
    element_id: i64,
    tags: &serde_json::Map<String, Value>,
    municipality_code: Option<i32>,
) -> DbOpenStreetMapStreetRecord {
    let tag = |key: &str| tags.get(key).and_then(Value::as_str).map(str::to_string);
    let official_tags = [
        tag("official_name"),
        tag("official_name:left"),
        tag("official_name:right"),
    ];
    let official_names = get_official_names(
        official_tags[0].as_deref(),
        official_tags[1].as_deref(),
        official_tags[2].as_deref(),
    );
    let official_names_disagree =
        official_tags.iter().any(Option::is_some) && official_names.iter().all(Option::is_none);
    let [official_name, official_name_left, official_name_right] = official_names;
    let saved_tags = STREET_TAGS
        .iter()
        .filter_map(|&(key, column, _)| {
            let value = match key {
                "official_name" => official_name.clone(),
                "official_name:left" => official_name_left.clone(),
                "official_name:right" => official_name_right.clone(),
                "proposed:name" => tag(key).or_else(|| tag("proposed_name")),
                _ => tag(key),
            };
            Some((column, value?))
        })
        .collect();
    DbOpenStreetMapStreetRecord {
        osm_id: osm_id.to_string(),
        element_type: element_type.to_string(),
        element_id,
        municipality_code,
        tags: saved_tags,
        official_names_disagree,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_db_openstreetmap_street_record() {
        let db_record = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some(66023),
            tags: HashMap::from([
                ("highway", "residential".to_string()),
                ("name", "Rue Sainte-Catherine".to_string()),
            ]),
            official_names_disagree: false,
        };

        assert_eq!(db_record.osm_id, "way/12345");
        assert_eq!(db_record.element_type, "way");
        assert_eq!(db_record.element_id, 12345);
        assert_eq!(db_record.municipality_code, Some(66023));
        assert_eq!(db_record.tags["highway"], "residential");
        assert_eq!(db_record.tags["name"], "Rue Sainte-Catherine");
    }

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
            "official_name": "Boulevard des Laurentides (Chomedey);Boulevard des Laurentides (Vimont)",
            "official_name:left": "Boulevard des Laurentides (Chomedey)",
            "official_name:right": "Boulevard des Laurentides (Vimont)",
        });
        let record = create_street_record("way/1", "way", 1, tags.as_object().unwrap(), None);
        for (column, expected) in [
            ("ref", Some("344")),
            ("ref_name", Some("Boulevard des Laurentides (Chomedey)")),
            ("proposed_name", Some("Rue B")),
            ("bridge_name", Some("Pont Pie-IX")),
            ("tunnel_name", None),
            (
                "official_name_left",
                Some("Boulevard des Laurentides (Chomedey)"),
            ),
            (
                "official_name_right",
                Some("Boulevard des Laurentides (Vimont)"),
            ),
            ("official_name", None),
        ] {
            let actual = record.tags.get(column).map(String::as_str);
            assert_eq!(actual, expected, "{column}");
        }
        let both = json!({"proposed:name": "Rue A", "proposed_name": "Rue B"});
        let record = create_street_record("way/1", "way", 1, both.as_object().unwrap(), None);
        assert_eq!(record.tags["proposed_name"], "Rue A");
    }

    #[test]
    fn test_create_street_record_official_names_disagree() {
        let left = "Boulevard des Laurentides (Vimont)";
        let right = "Boulevard des Laurentides (Auteuil)";
        // (description, official_name, official_name:left, official_name:right, expected)
        let cases = [
            ("no official name", None, None, None, false),
            (
                "one official name",
                Some(left.to_string()),
                None,
                None,
                false,
            ),
            (
                "list in the order of the sides",
                Some(format!("{left};{right}")),
                Some(left),
                Some(right),
                false,
            ),
            (
                "list in the other order",
                Some(format!("{right};{left}")),
                Some(left),
                Some(right),
                true,
            ),
            ("sides without list", None, Some(left), Some(right), true),
            (
                "list without sides",
                Some(format!("{left};{right}")),
                None,
                None,
                true,
            ),
        ];
        for (description, official_name, left, right, expected) in cases {
            let mut tags = serde_json::Map::new();
            let values = [
                ("official_name", official_name),
                ("official_name:left", left.map(str::to_string)),
                ("official_name:right", right.map(str::to_string)),
            ];
            for (key, value) in values {
                if let Some(value) = value {
                    tags.insert(key.to_string(), json!(value));
                }
            }
            let record = create_street_record("way/1", "way", 1, &tags, None);
            assert_eq!(record.official_names_disagree, expected, "{description}");
        }
    }

    #[test]
    fn test_get_official_names() {
        let (north, south) = ("Rue A (Nord)", "Rue A (Sud)");
        let list = "Rue A (Nord);Rue A (Sud)";
        // (official_name, official_name:left, official_name:right, expected names of the street and of its sides)
        let cases = [
            (None, None, None, [None, None, None]),
            (Some(north), None, None, [Some(north), None, None]),
            (
                Some(list),
                Some(north),
                Some(south),
                [None, Some(north), Some(south)],
            ),
            // Some of the three tags of a name per side
            (None, Some(north), Some(south), [None, None, None]),
            (Some(list), None, None, [None, None, None]),
            (Some(list), Some(north), None, [None, None, None]),
            (Some(north), Some(north), Some(south), [None, None, None]),
            // Sides in the other order than the list
            (Some(list), Some(south), Some(north), [None, None, None]),
        ];
        for (official_name, left, right, expected) in cases {
            assert_eq!(
                get_official_names(official_name, left, right),
                expected.map(|name| name.map(str::to_string)),
                "{official_name:?} {left:?} {right:?}"
            );
        }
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
        assert_eq!(record.tags["name"], "Rue A");
        assert_eq!(record.tags["highway"], "residential");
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
    fn test_overpass_runtime_error() {
        const TIMED_OUT: &str =
            "runtime error: Query timed out in \"query\" at line 3 after 91 seconds.";
        // (description, response, expected error)
        let cases = [
            (
                "complete response",
                json!({"elements": [{"id": 1}]}).to_string(),
                None,
            ),
            (
                "timed out with partial elements",
                json!({"elements": [{"id": 1}], "remark": TIMED_OUT}).to_string(),
                Some(TIMED_OUT),
            ),
            (
                "timed out without elements",
                json!({"elements": [], "remark": TIMED_OUT}).to_string(),
                Some(TIMED_OUT),
            ),
            (
                "remark which is not an error",
                json!({"elements": [], "remark": "some note"}).to_string(),
                None,
            ),
            (
                "remark of another type",
                json!({"elements": [], "remark": 3}).to_string(),
                None,
            ),
            ("not JSON", "<html>".to_string(), None),
            ("empty", String::new(), None),
        ];
        for (description, response, expected) in cases {
            assert_eq!(
                overpass_runtime_error(&response).as_deref(),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_parse_streets_errors() {
        for response in ["not json", r#"{"no_elements": []}"#] {
            assert!(parse_streets(response, None).is_err(), "{}", response);
        }
    }

    #[test]
    fn test_street_upsert_sql() {
        let sql = street_upsert_sql("t");
        // (part of the clause, expected in it): the id of the OSM element is never updated
        let cases = [
            ("municipality_code = EXCLUDED.municipality_code", true),
            ("COALESCE(\"t\".municipality_code, 0) IS DISTINCT FROM COALESCE(EXCLUDED.municipality_code, 0)", true),
            ("COALESCE(\"t\".name, '') IS DISTINCT FROM COALESCE(EXCLUDED.name, '')", true),
            ("\"t\".geog IS DISTINCT FROM EXCLUDED.geog", true),
            ("osm_id = EXCLUDED.osm_id", false),
            ("element_id = EXCLUDED", false),
        ];
        for (part, expected) in cases {
            assert_eq!(sql.contains(part), expected, "{part}");
        }
        assert!(
            sql.starts_with(" ON CONFLICT (osm_id) DO UPDATE SET "),
            "{sql}"
        );
    }
}
