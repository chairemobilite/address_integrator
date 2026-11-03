//! Simple addresses (civic number without suffix nor unit) of the property registry found with the same civic
//! number on the same street in the RQA, and also in the DGEQ, shown on the map in the address validation,
//! with the other property registry addresses and why they are not combined yet.
//! On a street in sections, a property registry unit uses the section it is linked to (see `source_links`);
//! units of a street in sections without a link are doubtful.

use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use shared::types::address_validation::distance_m;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::address_decisions::get_ignored_pr_addresses;
use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
    get_full_dgeq_addresses_view,
};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::rqa::connection::get_full_table_name as get_full_rqa_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Address of a source with the street keys it can match
#[derive(Debug, Clone)]
struct KeyedAddress {
    keys: Vec<String>,
    civic: i32,
    /// No civic suffix, no unit and no civic number range
    simple: bool,
}

/// Whether each (street key, civic number) of a source has only simple addresses
type SimpleIndex = HashMap<(String, i32), bool>;

fn simple_index(addresses: &[KeyedAddress]) -> SimpleIndex {
    let mut index = SimpleIndex::new();
    for address in addresses {
        for key in &address.keys {
            *index.entry((key.clone(), address.civic)).or_insert(true) &= address.simple;
        }
    }
    index
}

fn only_simple(index: &SimpleIndex, key: &str, civic: i32) -> bool {
    index.get(&(key.to_string(), civic)) == Some(&true)
}

/// Why a property registry address is not combined
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Unmatched {
    /// On a street in sections, without a link to a section
    Doubtful,
    /// With a civic suffix, a unit or a civic number range, in the property registry or the RQA
    NotSimple,
    /// Civic number not found on the street in the RQA
    NotInRqa,
}

/// Street key of a property registry address matched in the RQA, with whether the DGEQ has it too, else why it
/// is not matched. The DGEQ has no discriminator: it is matched on the key of the name without discriminator.
fn match_address(
    address: &KeyedAddress,
    pr: &SimpleIndex,
    rqa: &SimpleIndex,
    dgeq: &SimpleIndex,
    base_keys: &HashMap<String, String>,
) -> Result<(String, bool), Unmatched> {
    if address.keys.is_empty() {
        return Err(Unmatched::Doubtful);
    }
    if !address.simple {
        return Err(Unmatched::NotSimple);
    }
    let Some(key) = address
        .keys
        .iter()
        .find(|key| only_simple(pr, key, address.civic) && only_simple(rqa, key, address.civic))
    else {
        let in_rqa = address
            .keys
            .iter()
            .any(|key| rqa.contains_key(&(key.clone(), address.civic)));
        return Err(if in_rqa {
            Unmatched::NotSimple
        } else {
            Unmatched::NotInRqa
        });
    };
    let base = base_keys.get(key).unwrap_or(key);
    Ok((key.clone(), only_simple(dgeq, base, address.civic)))
}

/// Property registry address of a unit, on one of the full street names of the unit
struct PrAddress {
    id_provinc: String,
    street_name: String,
    civic: i32,
    simple: bool,
    /// The unit has dwellings (`building_flats`)
    has_flats: bool,
    lon: f64,
    lat: f64,
    in_bounds: bool,
}

/// Property registry addresses of the municipalities of the units in the bounds, with the civic numbers of
/// the units in the bounds, by municipality code
async fn pr_addresses(bounds: [f64; 4]) -> Result<HashMap<i32, Vec<PrAddress>>> {
    let pool = get_shared_pool(None).await;
    let rows = sqlx::query(&format!(
        r#"
        WITH bbox AS (
            SELECT DISTINCT a.code_int, a.address_civic_number_start AS civic
            FROM {units} p
            JOIN {addresses} a ON a.id_provinc = p.id_provinc
            WHERE p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography
                AND a.address_civic_number_start IS NOT NULL AND a.code_int IS NOT NULL
        )
        SELECT a.code_int, a.id_provinc, upper(a.address_street_name) AS short_name, b.civic,
            a.address_civic_letter_start IS NULL AND a.address_app_number IS NULL
                AND a.address_civic_number_end IS NULL AS simple,
            COALESCE(p.building_flats, 0) > 0 AS has_flats,
            ST_X(p.geog::geometry) AS lon, ST_Y(p.geog::geometry) AS lat,
            p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography AS in_bounds
        FROM bbox b
        JOIN {addresses} a ON a.code_int = b.code_int AND a.address_civic_number_start = b.civic
        JOIN {units} p ON p.id_provinc = a.id_provinc
        WHERE p.geog IS NOT NULL AND a.address_street_name IS NOT NULL
        "#,
        units = get_full_property_registry_table(),
        addresses = get_full_pr_addresses_table(),
    ))
    .bind(bounds[0])
    .bind(bounds[1])
    .bind(bounds[2])
    .bind(bounds[3])
    .fetch_all(&pool)
    .await?;
    let mut by_code: HashMap<i32, Vec<sqlx::postgres::PgRow>> = HashMap::new();
    for row in rows {
        by_code.entry(row.get("code_int")).or_default().push(row);
    }
    let mut addresses = HashMap::new();
    for (code, rows) in by_code {
        let ids: Vec<String> = rows.iter().map(|r| r.get("id_provinc")).collect();
        // The full street names (with generic, link and orientation) are only in the street names view
        let names: Vec<(String, Vec<String>)> = sqlx::query_as(&format!(
            "SELECT street_name, id_provincs FROM {} WHERE municipality_code = $1 AND id_provincs && $2::varchar[]",
            get_full_pr_street_names_view()
        ))
        .bind(code)
        .bind(&ids)
        .fetch_all(&pool)
        .await?;
        let mut names_by_id: HashMap<&str, Vec<&String>> = HashMap::new();
        for (name, ids) in &names {
            for id in ids {
                names_by_id.entry(id).or_default().push(name);
            }
        }
        let mut code_addresses = Vec::new();
        for row in &rows {
            let id: String = row.get("id_provinc");
            let short_name: String = row.get("short_name");
            for name in names_by_id.get(id.as_str()).into_iter().flatten() {
                if !name.to_uppercase().contains(&short_name) {
                    continue;
                }
                code_addresses.push(PrAddress {
                    id_provinc: id.clone(),
                    street_name: (*name).clone(),
                    civic: row.get("civic"),
                    simple: row.get("simple"),
                    has_flats: row.get("has_flats"),
                    lon: row.get("lon"),
                    lat: row.get("lat"),
                    in_bounds: row.get("in_bounds"),
                });
            }
        }
        addresses.insert(code, code_addresses);
    }
    Ok(addresses)
}

/// Street keys of each property registry address: the key of its linked section on a street in sections,
/// none when it is on a street in sections without a link (doubtful), else the keys of its street name
async fn pr_keys(code: i32, addresses: &[PrAddress]) -> Result<Vec<Vec<String>>> {
    let names: Vec<&String> = addresses.iter().map(|a| &a.street_name).collect();
    let links: Vec<(String, String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT l.source_id, l.source_street_name, c.rqrr_name FROM {} l \
         LEFT JOIN {} c ON c.id = l.combined_street_id \
         WHERE l.source = 'pr' AND l.source_street_name = ANY($1)",
        get_full_combined_street_source_links_table(),
        get_full_combined_streets_table()
    ))
    .bind(&names)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    let mut keys_by_name: HashMap<String, Vec<String>> = HashMap::new();
    for (key, names) in get_pr_names_by_key(code).await? {
        for name in names {
            keys_by_name.entry(name).or_default().push(key.clone());
        }
    }
    Ok(addresses
        .iter()
        .map(|address| {
            let section = links
                .iter()
                .find(|(id, name, _)| *id == address.id_provinc && *name == address.street_name);
            match section {
                Some((_, _, rqrr_name)) => rqrr_name.iter().map(|n| street_key(n, code)).collect(),
                None if links
                    .iter()
                    .any(|(_, name, _)| *name == address.street_name) =>
                {
                    vec![]
                }
                None => keys_by_name
                    .get(&address.street_name)
                    .cloned()
                    .unwrap_or_default(),
            }
        })
        .collect())
}

/// Addresses of the property registry units in the bounds (west, south, east, north), as a GeoJSON
/// FeatureCollection of the unit points with `combinee`. The matched simple addresses have the civic number, the
/// RQA street name, the corrected (homogenized) name of its combined street (`rue`), `dgeq`, `logements`
/// (whether the unit has dwellings) and the distance to the RQA point in meters (`distance_rqa_m`). The others
/// have the civic number, the property registry street name, the municipality `code`, why they are not
/// combined (`raison`, see `Unmatched`) and whether they were ignored by hand (`ignoree`, with
/// `raison_ignoree`).
pub async fn get_matched_addresses_geojson(bounds: [f64; 4]) -> Result<Value> {
    let mut features = Vec::new();
    for (code, addresses) in pr_addresses(bounds).await? {
        let pr: Vec<KeyedAddress> = addresses
            .iter()
            .zip(pr_keys(code, &addresses).await?)
            .map(|(address, keys)| KeyedAddress {
                keys,
                civic: address.civic,
                simple: address.simple,
            })
            .collect();
        let civics: Vec<i32> = pr.iter().map(|a| a.civic).collect();
        let (rqa, rqa_names, rqa_points) = rqa_addresses(code, &civics).await?;
        let corrected = combined_names(code, &rqa_names).await?;
        let (pr_index, rqa, dgeq) = (
            simple_index(&pr),
            simple_index(&rqa),
            simple_index(&dgeq_addresses(code, &civics).await?),
        );
        let base_keys: HashMap<String, String> = rqa_names
            .iter()
            .map(|name| {
                let base = name.split(" (").next().unwrap_or(name);
                (street_key(name, code), street_key(base, code))
            })
            .collect();
        let names_by_key: HashMap<String, &String> = rqa_names
            .iter()
            .map(|name| (street_key(name, code), name))
            .collect();
        let ignored = get_ignored_pr_addresses(code).await?;
        // A unit has one address row per dwelling: one point per unit, civic number and street
        let mut seen = HashSet::new();
        for (address, keyed) in addresses.iter().zip(&pr) {
            if !address.in_bounds
                || !seen.insert((&address.id_provinc, address.civic, &address.street_name))
            {
                continue;
            }
            let (key, in_dgeq) = match match_address(keyed, &pr_index, &rqa, &dgeq, &base_keys) {
                Ok(matched) => matched,
                Err(reason) => {
                    let ignored_reason = ignored.get(&(
                        address.id_provinc.clone(),
                        address.civic,
                        address.street_name.clone(),
                    ));
                    features.push(json!({
                        "type": "Feature",
                        "properties": {
                            "combinee": false,
                            "raison": reason,
                            "ignoree": ignored_reason.is_some(),
                            "raison_ignoree": ignored_reason.cloned().flatten(),
                            "numero": address.civic,
                            "odonyme": address.street_name,
                            "id_provinc": address.id_provinc,
                            "code": code,
                        },
                        "geometry": { "type": "Point", "coordinates": [address.lon, address.lat] },
                    }));
                    continue;
                }
            };
            let rqa_name = names_by_key.get(&key);
            let distance = rqa_points
                .get(&(key.clone(), address.civic))
                .and_then(|&(lon, lat)| {
                    distance_m(Some(address.lat), Some(address.lon), Some(lat), Some(lon))
                });
            features.push(json!({
                "type": "Feature",
                "properties": {
                    "combinee": true,
                    "numero": address.civic,
                    "odonyme": rqa_name,
                    "rue": rqa_name.and_then(|name| corrected.get(*name)),
                    "distance_rqa_m": distance,
                    "id_provinc": address.id_provinc,
                    "dgeq": in_dgeq,
                    "logements": address.has_flats,
                },
                "geometry": { "type": "Point", "coordinates": [address.lon, address.lat] },
            }));
        }
    }
    Ok(json!({ "type": "FeatureCollection", "features": features }))
}

/// (longitude, latitude) of a RQA address, by street key and civic number
type RqaPoints = HashMap<(String, i32), (f64, f64)>;

/// Current RQA addresses of the municipality with the civic numbers, with their distinct street names and
/// their points
async fn rqa_addresses(
    code: i32,
    civics: &[i32],
) -> Result<(Vec<KeyedAddress>, HashSet<String>, RqaPoints)> {
    let rows = sqlx::query(&format!(
        "SELECT odonyme_recompose_normal AS name, numero_municipal AS civic, \
         numero_municipal_suffixe IS NULL AND numero_unite IS NULL AS simple, \
         ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat \
         FROM {} WHERE municipality_code = $1 AND date_fin IS NULL \
         AND numero_municipal = ANY($2) AND odonyme_recompose_normal IS NOT NULL",
        get_full_rqa_table()
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    let names = rows.iter().map(|r| r.get::<String, _>("name")).collect();
    let mut points = RqaPoints::new();
    for r in &rows {
        if let (Some(lon), Some(lat)) = (r.get("lon"), r.get("lat")) {
            let key = (
                street_key(&r.get::<String, _>("name"), code),
                r.get("civic"),
            );
            points.entry(key).or_insert((lon, lat));
        }
    }
    let addresses = rows
        .iter()
        .map(|r| KeyedAddress {
            keys: vec![street_key(&r.get::<String, _>("name"), code)],
            civic: r.get("civic"),
            simple: r.get("simple"),
        })
        .collect();
    Ok((addresses, names, points))
}

/// Corrected (homogenized) name of the combined streets of the municipality, by their RQA name
async fn combined_names(code: i32, rqa_names: &HashSet<String>) -> Result<HashMap<String, String>> {
    let names: Vec<&String> = rqa_names.iter().collect();
    let rows: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT rqa_name, corrected FROM {} \
         WHERE municipality_code = $1 AND rqa_name = ANY($2) AND corrected IS NOT NULL",
        get_full_combined_streets_table()
    ))
    .bind(code)
    .bind(&names)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows.into_iter().collect())
}

/// DGEQ addresses of the municipality with the civic numbers
async fn dgeq_addresses(code: i32, civics: &[i32]) -> Result<Vec<KeyedAddress>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT dgeq_odonym_street_name AS name, civic_number AS civic, \
         civic_number_suffix IS NULL AND unit_number IS NULL AND unit_number_suffix IS NULL AS simple \
         FROM {} WHERE municipality_code = $1 AND civic_number = ANY($2) \
         AND dgeq_odonym_street_name IS NOT NULL",
        get_full_dgeq_addresses_view()
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(rows
        .iter()
        .map(|r| KeyedAddress {
            keys: vec![street_key(&r.get::<String, _>("name"), code)],
            civic: r.get("civic"),
            simple: r.get("simple"),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(key: &str, civic: i32, simple: bool) -> KeyedAddress {
        KeyedAddress {
            keys: vec![key.to_string()],
            civic,
            simple,
        }
    }

    #[test]
    fn test_match_address() {
        let base_keys =
            HashMap::from([("route 199 (fatima)".to_string(), "route 199".to_string())]);
        let pr = address("route 199 (fatima)", 371, true);
        use Unmatched::*;
        let cases: Vec<(
            &str,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Result<bool, Unmatched>,
        )> = vec![
            (
                "not in RQA",
                vec![pr.clone()],
                vec![],
                vec![],
                Err(NotInRqa),
            ),
            (
                "RQA only",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![],
                Ok(false),
            ),
            (
                "RQA and DGEQ without discriminator",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![address("route 199", 371, true)],
                Ok(true),
            ),
            (
                "RQA on another section",
                vec![pr.clone()],
                vec![address("route 199 (havre-aux-maisons)", 371, true)],
                vec![],
                Err(NotInRqa),
            ),
            (
                "RQA with a suffix too",
                vec![pr.clone()],
                vec![
                    address("route 199 (fatima)", 371, true),
                    address("route 199 (fatima)", 371, false),
                ],
                vec![],
                Err(NotSimple),
            ),
            (
                "property registry unit with a unit too",
                vec![pr.clone(), address("route 199 (fatima)", 371, false)],
                vec![address("route 199 (fatima)", 371, true)],
                vec![],
                Err(NotSimple),
            ),
            (
                "DGEQ with units",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![address("route 199", 371, false)],
                Ok(false),
            ),
        ];
        for (name, all_pr, rqa, dgeq, expected) in cases {
            let result = match_address(
                &pr,
                &simple_index(&all_pr),
                &simple_index(&rqa),
                &simple_index(&dgeq),
                &base_keys,
            );
            assert_eq!(result.map(|(_, in_dgeq)| in_dgeq), expected, "{name}");
        }
    }

    #[test]
    fn test_match_address_of_the_address_itself() {
        use Unmatched::*;
        let rqa = simple_index(&[address("rue a", 1, true)]);
        let cases: Vec<(&str, KeyedAddress, Result<bool, Unmatched>)> = vec![
            ("simple", address("rue a", 1, true), Ok(false)),
            ("with a suffix", address("rue a", 1, false), Err(NotSimple)),
            (
                "doubtful, without key",
                KeyedAddress {
                    keys: vec![],
                    civic: 1,
                    simple: true,
                },
                Err(Doubtful),
            ),
        ];
        for (name, pr, expected) in cases {
            let index = simple_index(std::slice::from_ref(&pr));
            let result = match_address(&pr, &index, &rqa, &SimpleIndex::new(), &HashMap::new());
            assert_eq!(result.map(|(_, in_dgeq)| in_dgeq), expected, "{name}");
        }
    }
}
