//! Simple addresses (civic number without suffix nor unit) of the property registry found with the same civic
//! number on the same street in the RQA, and also in the DGEQ, shown on the map in the address validation,
//! with the other property registry addresses and why they are not combined yet.
//! On a street in sections, a property registry unit uses the section it is linked to (see `source_links`);
//! units of a street in sections without a link are doubtful.

use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use shared::types::address_validation::distance_m;
use shared::types::address_validation::pr_matricule;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::address_decisions::get_pr_address_decisions;
use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
    get_full_dgeq_addresses_view,
};
use crate::db::combined::missing_rqa_units::{missing_units, missing_units_text, rqa_key};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_property_registry_table,
};
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use crate::db::rqa::corrected_units::{
    civic_suffix_sql, decision_sql, invalid_suffix_sql, unit_sql,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Address of a source with the street keys it can match
#[derive(Debug, Clone)]
pub(super) struct KeyedAddress {
    pub(super) keys: Vec<String>,
    pub(super) civic: i32,
    /// No civic suffix, no unit and no civic number range
    pub(super) simple: bool,
}

/// Whether each (street key, civic number) of a source has only simple addresses
pub(super) type SimpleIndex = HashMap<(String, i32), bool>;

pub(super) fn simple_index(addresses: &[KeyedAddress]) -> SimpleIndex {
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
    /// With a civic suffix, a unit or a civic number range in the property registry, or a civic suffix in the RQA
    NotSimple,
    /// Civic number not found on the street in the RQA
    NotInRqa,
    /// RQA civic suffix neither a letter, a fraction nor a number (e.g. B6), to put in the unit or the suffix by
    /// hand (see `corrected_units`)
    InvalidSuffix,
}

/// (Street key, civic number) of the RQA addresses with an invalid civic suffix to validate
pub(super) type ToValidate = HashSet<(String, i32)>;

/// Street key of a property registry address matched in the RQA, with whether the DGEQ has it too, else why it
/// is not matched. The DGEQ has no discriminator: it is matched on the key of the name without discriminator.
fn match_address(
    address: &KeyedAddress,
    pr: &SimpleIndex,
    rqa: &SimpleIndex,
    rqa_to_validate: &ToValidate,
    dgeq: &SimpleIndex,
    base_keys: &HashMap<String, String>,
) -> Result<(String, bool), Unmatched> {
    if address.keys.is_empty() {
        return Err(Unmatched::Doubtful);
    }
    if !address.simple {
        return Err(Unmatched::NotSimple);
    }
    if address
        .keys
        .iter()
        .any(|key| rqa_to_validate.contains(&(key.clone(), address.civic)))
    {
        return Err(Unmatched::InvalidSuffix);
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
pub(super) struct PrAddress {
    pub(super) id_provinc: String,
    pub(super) street_name: String,
    pub(super) civic: i32,
    pub(super) simple: bool,
    /// Units in the numeric civic letters (see `pr_letter_units`)
    pub(super) letter_units: Vec<String>,
    /// Civic letter which is not a unit (e.g. A)
    suffix: Option<String>,
    /// The unit has dwellings (`building_flats`)
    has_flats: bool,
    pub(super) lon: f64,
    pub(super) lat: f64,
    in_bounds: bool,
}

/// Area of the property registry addresses to get
pub(super) enum Area {
    /// West, south, east, north
    Bounds([f64; 4]),
    /// Municipality code
    Municipality(i32),
}

/// Maximum number of units of a property registry range of numeric civic letters, beyond which it is not
/// taken as units
const MAX_LETTER_UNITS: u32 = 100;

/// Units in the numeric civic letters of a property registry address: the start letter (38 and 1 is unit 1 of
/// 38), every unit of a range on the same civic number (38-1 - 38-3 is units 1 to 3 of 38), none when the
/// letters are not numeric
fn pr_letter_units(
    civic_start: i32,
    letter_start: Option<&str>,
    civic_end: Option<i32>,
    letter_end: Option<&str>,
) -> Vec<String> {
    let Some(start) = letter_start.and_then(|l| l.parse::<u32>().ok()) else {
        return vec![];
    };
    let end = letter_end
        .and_then(|l| l.parse::<u32>().ok())
        .filter(|end| {
            civic_end.unwrap_or(civic_start) == civic_start
                && (start..start + MAX_LETTER_UNITS).contains(end)
        })
        .unwrap_or(start);
    (start..=end).map(|unit| unit.to_string()).collect()
}

/// Label of a property registry address on the map: its civic number with its civic letter (38A) or its units
/// in the numeric civic letters (1-38, 1-38 à 3-38)
fn address_label(address: &PrAddress) -> String {
    let civic = address.civic;
    match address.letter_units.as_slice() {
        [] => format!("{civic}{}", address.suffix.as_deref().unwrap_or_default()),
        [unit] => format!("{unit}-{civic}"),
        [first, .., last] => format!("{first}-{civic} à {last}-{civic}"),
    }
}

/// Property registry addresses by municipality code: of the municipality, or of the municipalities of the units
/// in the bounds, with the civic numbers of the units in the bounds
pub(super) async fn pr_addresses(area: Area) -> Result<HashMap<i32, Vec<PrAddress>>> {
    let pool = get_shared_pool(None).await;
    let (filter, in_bounds) = match area {
        Area::Bounds(_) => (
            "p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography",
            "p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography",
        ),
        Area::Municipality(_) => ("a.code_int = $1", "true"),
    };
    let sql = format!(
        r#"
        WITH bbox AS (
            SELECT DISTINCT a.code_int, a.address_civic_number_start AS civic
            FROM {units} p
            JOIN {addresses} a ON a.id_provinc = p.id_provinc
            WHERE {filter}
                AND a.address_civic_number_start IS NOT NULL AND a.code_int IS NOT NULL
        )
        SELECT a.code_int, a.id_provinc, upper(a.address_street_name) AS short_name, b.civic,
            a.address_civic_letter_start IS NULL AND a.address_app_number IS NULL
                AND a.address_civic_number_end IS NULL AS simple,
            a.address_civic_letter_start AS letter_start, a.address_civic_number_end AS civic_end,
            a.address_civic_letter_end AS letter_end,
            COALESCE(p.building_flats, 0) > 0 AS has_flats,
            ST_X(p.geog::geometry) AS lon, ST_Y(p.geog::geometry) AS lat,
            {in_bounds} AS in_bounds
        FROM bbox b
        JOIN {addresses} a ON a.code_int = b.code_int AND a.address_civic_number_start = b.civic
        JOIN {units} p ON p.id_provinc = a.id_provinc
        WHERE p.geog IS NOT NULL AND a.address_street_name IS NOT NULL
        "#,
        units = get_full_property_registry_table(),
        addresses = get_full_pr_addresses_table(),
    );
    let query = sqlx::query(&sql);
    let query = match area {
        Area::Bounds(bounds) => bounds
            .into_iter()
            .fold(query, |query, value| query.bind(value)),
        Area::Municipality(code) => query.bind(code),
    };
    let rows = query.fetch_all(&pool).await?;
    let mut by_code: HashMap<i32, Vec<sqlx::postgres::PgRow>> = HashMap::new();
    for row in rows {
        by_code.entry(row.get("code_int")).or_default().push(row);
    }
    let mut addresses = HashMap::new();
    for (code, rows) in by_code {
        // The full street names (with generic, link and orientation) are only in the street names view.
        // All the names of the municipality: filtering them by the ids of the rows (`&&`) compares
        // every pair of ids, much slower than reading them all
        let names: Vec<(String, Vec<String>)> = sqlx::query_as(&format!(
            "SELECT street_name, id_provincs FROM {} WHERE municipality_code = $1",
            get_full_pr_street_names_view()
        ))
        .bind(code)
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
                    suffix: row
                        .get::<Option<String>, _>("letter_start")
                        .filter(|letter| letter.parse::<u32>().is_err()),
                    letter_units: pr_letter_units(
                        row.get("civic"),
                        row.get("letter_start"),
                        row.get("civic_end"),
                        row.get("letter_end"),
                    ),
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
/// none when it is on a street in sections without a link (doubtful), else the keys of its street name; and
/// the keys of its street name in every case
pub(super) async fn pr_keys(
    code: i32,
    addresses: &[PrAddress],
) -> Result<Vec<(Vec<String>, Vec<String>)>> {
    let names: Vec<&String> = addresses.iter().map(|a| &a.street_name).collect();
    // `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let links: Vec<(String, String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT l.source_id, l.source_street_name, c.rqrr_name FROM {} l \
         LEFT JOIN {} c ON c.id = l.combined_street_id \
         WHERE l.source = 'pr' AND l.source_street_name IN (SELECT unnest($1::varchar[]))",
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
            let name_keys = keys_by_name
                .get(&address.street_name)
                .cloned()
                .unwrap_or_default();
            let section = links
                .iter()
                .find(|(id, name, _)| *id == address.id_provinc && *name == address.street_name);
            let keys = match section {
                Some((_, _, rqrr_name)) => rqrr_name.iter().map(|n| street_key(n, code)).collect(),
                None if links
                    .iter()
                    .any(|(_, name, _)| *name == address.street_name) =>
                {
                    vec![]
                }
                None => name_keys.clone(),
            };
            (keys, name_keys)
        })
        .collect())
}

/// Addresses of the property registry units in the bounds (west, south, east, north), as a GeoJSON
/// FeatureCollection of the unit points with `combinee`. The matched simple addresses have the civic number, the
/// RQA street name, the corrected (homogenized) name of its combined street (`rue`), the RQA units at this
/// civic number at the same point (`unites`, comma separated, combined on the property registry point; a unit
/// with its own point, `Étalement Horizontal`, is a combined address on its RQA point), the municipality `code`, `dgeq`, `logements`
/// (whether the unit has dwellings) and the distance to the RQA point in meters (`distance_rqa_m`). The others
/// have the civic number, the property registry street name, the RQA street name with this civic number on
/// the same street (`odonyme_rqa`), the units in the numeric civic letters (`unites_pr`) with those missing in
/// the RQA (`unites_manquantes_rqa`, see `missing_rqa_units`), `dgeq`, the municipality `code`, why they are not
/// combined (`raison`, see `Unmatched`) and the decision taken by hand (`decision`: `ignore` or `postpone`, with
/// `raison_decision`) and whether it is reported (`signalee`).
pub async fn get_matched_addresses_geojson(bounds: [f64; 4]) -> Result<Value> {
    let mut features = Vec::new();
    for (code, addresses) in pr_addresses(Area::Bounds(bounds)).await? {
        let (mut pr, name_keys): (Vec<KeyedAddress>, Vec<Vec<String>>) = addresses
            .iter()
            .zip(pr_keys(code, &addresses).await?)
            .map(|(address, (keys, name_keys))| {
                let keyed = KeyedAddress {
                    keys,
                    civic: address.civic,
                    simple: address.simple,
                };
                (keyed, name_keys)
            })
            .unzip();
        let civics: Vec<i32> = pr.iter().map(|a| a.civic).collect();
        let RqaAddresses {
            addresses: rqa,
            names: rqa_names,
            points: rqa_points,
            units: rqa_units,
            horizontal_units,
            to_validate: rqa_to_validate,
            keys_by_unit,
        } = rqa_addresses(code, &civics).await?;
        let rqa_index = simple_index(&rqa);
        for (address, keyed) in addresses.iter().zip(pr.iter_mut()) {
            let matricule = pr_matricule(&address.id_provinc).to_string();
            let matricule_keys = keys_by_unit.get(&(matricule, address.civic));
            keyed.keys =
                with_matricule_keys(&keyed.keys, address.civic, &rqa_index, matricule_keys);
        }
        let corrected = combined_names(code, &rqa_names).await?;
        let (pr_index, rqa, dgeq) = (
            simple_index(&pr),
            rqa_index,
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
        let decisions = get_pr_address_decisions(code).await?;
        // A unit has one address row per dwelling: one point per unit, civic number and street
        let mut seen = HashSet::new();
        for ((address, keyed), name_keys) in addresses.iter().zip(&pr).zip(&name_keys) {
            if !address.in_bounds
                || !seen.insert((&address.id_provinc, address.civic, &address.street_name))
            {
                continue;
            }
            let (key, in_dgeq) = match match_address(
                keyed,
                &pr_index,
                &rqa,
                &rqa_to_validate,
                &dgeq,
                &base_keys,
            ) {
                Ok(matched) => matched,
                Err(reason) => {
                    let decision = decisions.get(&(
                        address.id_provinc.clone(),
                        address.civic,
                        address.street_name.clone(),
                    ));
                    let rqa_key = rqa_key(name_keys, address.civic, &rqa);
                    let rqa_name = rqa_key.and_then(|key| names_by_key.get(key));
                    let missing_units = rqa_key.map(|key| {
                        missing_units(
                            &address.letter_units,
                            all_units(&rqa_units, &horizontal_units, &(key.clone(), address.civic))
                                .as_ref(),
                        )
                    });
                    let in_dgeq = name_keys.iter().any(|key| {
                        let base = base_keys.get(key).unwrap_or(key);
                        dgeq.contains_key(&(base.clone(), address.civic))
                    });
                    features.push(json!({
                        "type": "Feature",
                        "properties": {
                            "combinee": false,
                            "raison": reason,
                            "decision": decision.and_then(|d| d.action),
                            "signalee": decision.is_some_and(|d| d.report),
                            "raison_decision": decision.and_then(|d| d.reason.as_ref()),
                            "numero": address.civic,
                            "etiquette": address_label(address),
                            "odonyme": address.street_name,
                            "odonyme_rqa": rqa_name,
                            "unites_pr": match address.letter_units.as_slice() {
                                [] => None,
                                [unit] => Some(unit.clone()),
                                [first, .., last] => Some(format!("{first} à {last}")),
                            },
                            "unites_manquantes_rqa": missing_units
                                .filter(|units| !units.is_empty())
                                .map(|units| missing_units_text(address.letter_units.len(), &units)),
                            "dgeq": in_dgeq,
                            "id_provinc": address.id_provinc,
                            "code": code,
                        },
                        "geometry": { "type": "Point", "coordinates": [address.lon, address.lat] },
                    }));
                    continue;
                }
            };
            let rqa_name = names_by_key.get(&key);
            let units = rqa_units.get(&(key.clone(), address.civic));
            let horizontal = horizontal_units.get(&(key.clone(), address.civic));
            // The DGEQ has the units of a building as distinct addresses
            let in_dgeq = in_dgeq
                || (units.is_some() || horizontal.is_some()) && {
                    let base = base_keys.get(&key).unwrap_or(&key);
                    dgeq.contains_key(&(base.clone(), address.civic))
                };
            let distance = rqa_points
                .get(&(key.clone(), address.civic))
                .and_then(|&(lon, lat)| {
                    distance_m(Some(address.lat), Some(address.lon), Some(lat), Some(lon))
                });
            features.push(json!({
                "type": "Feature",
                "properties": {
                    "combinee": true,
                    "code": code,
                    "numero": address.civic,
                    "etiquette": address.civic.to_string(),
                    "odonyme": rqa_name,
                    "rue": rqa_name.and_then(|name| corrected.get(*name)),
                    "unites": units.map(|units| units.join(", ")),
                    "distance_rqa_m": distance,
                    "id_provinc": address.id_provinc,
                    "dgeq": in_dgeq,
                    "logements": address.has_flats,
                },
                "geometry": { "type": "Point", "coordinates": [address.lon, address.lat] },
            }));
            // A unit with its own point is a combined address on its RQA point
            for (unit, lon, lat) in horizontal.into_iter().flatten() {
                features.push(json!({
                    "type": "Feature",
                    "properties": {
                        "combinee": true,
                        "code": code,
                        "numero": address.civic,
                        "etiquette": format!("{unit}-{}", address.civic),
                        "odonyme": rqa_name,
                        "rue": rqa_name.and_then(|name| corrected.get(*name)),
                        "unites": unit,
                        "id_provinc": address.id_provinc,
                        "dgeq": in_dgeq,
                        "logements": address.has_flats,
                    },
                    "geometry": { "type": "Point", "coordinates": [lon, lat] },
                }));
            }
        }
    }
    Ok(json!({ "type": "FeatureCollection", "features": features }))
}

/// (longitude, latitude) of a RQA address, by street key and civic number
pub(super) type RqaPoints = HashMap<(String, i32), (f64, f64)>;

/// Sorted RQA unit numbers, by street key and civic number
pub(super) type RqaUnits = HashMap<(String, i32), Vec<String>>;

/// RQA units with their own point (`Étalement Horizontal`, e.g. chalets or mobile homes on the same property), with
/// their (longitude, latitude), by street key and civic number
pub(super) type RqaHorizontalUnits = HashMap<(String, i32), Vec<(String, f64, f64)>>;

/// Current RQA addresses of a municipality, see `rqa_addresses`
pub(super) struct RqaAddresses {
    pub(super) addresses: Vec<KeyedAddress>,
    /// Distinct street names
    pub(super) names: HashSet<String>,
    pub(super) points: RqaPoints,
    /// Units at the same point as their civic number (`Étalement Vertical` or without type), combined on the
    /// property registry point
    pub(super) units: RqaUnits,
    pub(super) horizontal_units: RqaHorizontalUnits,
    /// Those with an invalid civic suffix to validate (see `corrected_units`)
    pub(super) to_validate: ToValidate,
    /// Street keys of the RQA addresses by (matricule of their assessment unit, civic number)
    pub(super) keys_by_unit: KeysByUnit,
}

/// RQA street keys by (assessment unit matricule, civic number)
pub(super) type KeysByUnit = HashMap<(String, i32), Vec<String>>;

/// Street keys of a property registry address at `civic`: its own, followed by those of the RQA addresses whose
/// matricule is its unit with the same civic number when the civic number is not in the RQA on its own keys (a
/// street spelled differently in the property registry, or a street in sections without a link)
fn with_matricule_keys(
    keys: &[String],
    civic: i32,
    rqa: &SimpleIndex,
    matricule_keys: Option<&Vec<String>>,
) -> Vec<String> {
    let mut all = keys.to_vec();
    if !keys
        .iter()
        .any(|key| rqa.contains_key(&(key.clone(), civic)))
    {
        all.extend(
            matricule_keys
                .into_iter()
                .flatten()
                .filter(|key| !keys.contains(key))
                .cloned(),
        );
    }
    all
}

/// RQA units at a street key and civic number, on its point or their own point, none when without units
pub(super) fn all_units(
    units: &RqaUnits,
    horizontal_units: &RqaHorizontalUnits,
    key: &(String, i32),
) -> Option<Vec<String>> {
    let mut all: Vec<String> = units.get(key).cloned().unwrap_or_default();
    all.extend(
        horizontal_units
            .get(key)
            .into_iter()
            .flatten()
            .map(|(unit, ..)| unit.clone()),
    );
    (!all.is_empty()).then_some(all)
}

/// Unit numbers in numeric order, then the others in alphabetical order, without duplicates
fn sort_units(units: &mut Vec<String>) {
    units.sort_by_key(|unit| (unit.parse::<u32>().map_err(|_| unit.clone()), unit.clone()));
    units.dedup();
}

/// Current RQA addresses of the municipality with the civic numbers, except the ignored ones, simple when without
/// civic suffix (the units of a building are combined)
pub(super) async fn rqa_addresses(code: i32, civics: &[i32]) -> Result<RqaAddresses> {
    // `IN (SELECT unnest(...))` is a hashed semi-join: `= ANY($2)` reads the whole array (hundreds of
    // thousands of civic numbers in a city) for each row once the prepared statement has a generic plan
    let rows = sqlx::query(&format!(
        "SELECT odonyme_recompose_normal AS name, numero_municipal AS civic, {unit} AS unit, \
         {suffix} IS NULL AS simple, \
         COALESCE({invalid}, false) AND {decision} NOT IN ('unit', 'suffix') AS to_validate, \
         type_unite = 'Étalement Horizontal' AS horizontal, \
         ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, \
         matricule_unite_evaluation AS matricule \
         FROM {table} a WHERE municipality_code = $1 AND date_fin IS NULL \
         AND numero_municipal IN (SELECT unnest($2::int[])) AND odonyme_recompose_normal IS NOT NULL \
         AND {decision} <> 'ignore'",
        unit = unit_sql("a"),
        suffix = civic_suffix_sql("a"),
        invalid = invalid_suffix_sql("a"),
        decision = decision_sql("a"),
        table = get_full_rqa_table()
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    let names: HashSet<String> = rows.iter().map(|r| r.get::<String, _>("name")).collect();
    // Parsing a street name is costly: one key per distinct name, not per address
    let keys: HashMap<&String, String> = names
        .iter()
        .map(|name| (name, street_key(name, code)))
        .collect();
    let key_of = |r: &sqlx::postgres::PgRow| keys[&r.get::<String, _>("name")].clone();
    let mut points = RqaPoints::new();
    let mut units = RqaUnits::new();
    let mut horizontal_units = RqaHorizontalUnits::new();
    let mut to_validate = ToValidate::new();
    let mut keys_by_unit = KeysByUnit::new();
    for r in &rows {
        if let Some(matricule) = r.get::<Option<String>, _>("matricule") {
            let key = key_of(r);
            let unit_keys = keys_by_unit.entry((matricule, r.get("civic"))).or_default();
            if !unit_keys.contains(&key) {
                unit_keys.push(key);
            }
        }
        if r.get("to_validate") {
            to_validate.insert((key_of(r), r.get("civic")));
        }
        let lon_lat: (Option<f64>, Option<f64>) = (r.get("lon"), r.get("lat"));
        if let Some(unit) = r.get::<Option<String>, _>("unit") {
            let key = (key_of(r), r.get("civic"));
            match (r.get::<Option<bool>, _>("horizontal"), lon_lat) {
                (Some(true), (Some(lon), Some(lat))) => horizontal_units
                    .entry(key)
                    .or_default()
                    .push((unit, lon, lat)),
                _ => units.entry(key).or_default().push(unit),
            }
        }
        if let (Some(lon), Some(lat)) = lon_lat {
            let key = (key_of(r), r.get("civic"));
            points.entry(key).or_insert((lon, lat));
        }
    }
    let addresses = rows
        .iter()
        .map(|r| KeyedAddress {
            keys: vec![key_of(r)],
            civic: r.get("civic"),
            simple: r.get("simple"),
        })
        .collect();
    units.values_mut().for_each(sort_units);
    Ok(RqaAddresses {
        addresses,
        names,
        points,
        units,
        horizontal_units,
        to_validate,
        keys_by_unit,
    })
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
    // `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT dgeq_odonym_street_name AS name, civic_number AS civic, \
         civic_number_suffix IS NULL AND unit_number IS NULL AND unit_number_suffix IS NULL AS simple \
         FROM {} WHERE municipality_code = $1 AND civic_number IN (SELECT unnest($2::int[])) \
         AND dgeq_odonym_street_name IS NOT NULL",
        get_full_dgeq_addresses_view()
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    // Parsing a street name is costly: one key per distinct name, not per address
    let mut keys: HashMap<String, String> = HashMap::new();
    for r in &rows {
        keys.entry(r.get("name"))
            .or_insert_with_key(|name| street_key(name, code));
    }
    Ok(rows
        .iter()
        .map(|r| KeyedAddress {
            keys: vec![keys[&r.get::<String, _>("name")].clone()],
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
    fn test_address_label() {
        let cases = [
            ("civic only", None, vec![], "38"),
            ("suffix", Some("A"), vec![], "38A"),
            ("unit", None, vec!["1"], "1-38"),
            ("range of units", None, vec!["1", "2", "3"], "1-38 à 3-38"),
        ];
        for (name, suffix, units, expected) in cases {
            let address = PrAddress {
                id_provinc: String::new(),
                street_name: String::new(),
                civic: 38,
                simple: false,
                letter_units: units.into_iter().map(String::from).collect(),
                suffix: suffix.map(String::from),
                has_flats: false,
                lon: 0.0,
                lat: 0.0,
                in_bounds: true,
            };
            assert_eq!(address_label(&address), expected, "{name}");
        }
    }

    #[test]
    fn test_pr_letter_units() {
        let cases = [
            ("letter", 38, Some("A"), None, None, vec![]),
            ("no letter", 38, None, Some(40), None, vec![]),
            ("unit", 38, Some("1"), None, None, vec!["1"]),
            (
                "range",
                38,
                Some("1"),
                Some(38),
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "range without end civic",
                38,
                Some("1"),
                None,
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "on another civic",
                38,
                Some("1"),
                Some(40),
                Some("3"),
                vec!["1"],
            ),
            ("reversed", 38, Some("3"), Some(38), Some("1"), vec!["3"]),
            ("too long", 38, Some("1"), Some(38), Some("500"), vec!["1"]),
            ("letter end", 38, Some("1"), Some(38), Some("C"), vec!["1"]),
        ];
        for (name, civic, start, civic_end, end, expected) in cases {
            assert_eq!(
                pr_letter_units(civic, start, civic_end, end),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn test_all_units() {
        let key = ("chemin park".to_string(), 38);
        let units = |list: &[&str]| -> RqaUnits {
            HashMap::from([(key.clone(), list.iter().map(|u| u.to_string()).collect())])
        };
        let horizontal = |list: &[&str]| -> RqaHorizontalUnits {
            HashMap::from([(
                key.clone(),
                list.iter().map(|u| (u.to_string(), 0.0, 0.0)).collect(),
            )])
        };
        let to_vec = |list: &[&str]| list.iter().map(|u| u.to_string()).collect::<Vec<_>>();
        let cases = [
            ("none", RqaUnits::new(), RqaHorizontalUnits::new(), None),
            (
                "vertical",
                units(&["1"]),
                RqaHorizontalUnits::new(),
                Some(to_vec(&["1"])),
            ),
            (
                "horizontal",
                RqaUnits::new(),
                horizontal(&["2"]),
                Some(to_vec(&["2"])),
            ),
            (
                "both",
                units(&["1"]),
                horizontal(&["2"]),
                Some(to_vec(&["1", "2"])),
            ),
        ];
        for (name, units, horizontal, expected) in cases {
            assert_eq!(all_units(&units, &horizontal, &key), expected, "{name}");
        }
    }

    #[test]
    fn test_sort_units() {
        let cases = [
            ("numeric order", vec!["10", "2", "1"], vec!["1", "2", "10"]),
            ("letters after", vec!["B", "3", "A"], vec!["3", "A", "B"]),
            ("duplicates", vec!["2", "1", "2"], vec!["1", "2"]),
        ];
        for (name, units, expected) in cases {
            let mut units: Vec<String> = units.into_iter().map(String::from).collect();
            sort_units(&mut units);
            assert_eq!(units, expected, "{name}");
        }
    }

    #[test]
    fn test_match_address() {
        let base_keys =
            HashMap::from([("route 199 (fatima)".to_string(), "route 199".to_string())]);
        let pr = address("route 199 (fatima)", 371, true);
        use Unmatched::*;
        /// (name, all property registry addresses, RQA addresses, DGEQ addresses, expected match)
        type Case<'a> = (
            &'a str,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Result<bool, Unmatched>,
        );
        let cases: Vec<Case> = vec![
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
                &ToValidate::new(),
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
        let invalid_suffix = ToValidate::from([("rue a".to_string(), 1)]);
        let none = ToValidate::new();
        let cases: Vec<(&str, KeyedAddress, &ToValidate, Result<bool, Unmatched>)> = vec![
            ("simple", address("rue a", 1, true), &none, Ok(false)),
            (
                "with a suffix",
                address("rue a", 1, false),
                &none,
                Err(NotSimple),
            ),
            (
                "RQA suffix to validate",
                address("rue a", 1, true),
                &invalid_suffix,
                Err(InvalidSuffix),
            ),
            (
                "RQA suffix to validate, with a suffix too",
                address("rue a", 1, false),
                &invalid_suffix,
                Err(NotSimple),
            ),
            (
                "doubtful, without key",
                KeyedAddress {
                    keys: vec![],
                    civic: 1,
                    simple: true,
                },
                &invalid_suffix,
                Err(Doubtful),
            ),
        ];
        for (name, pr, to_validate, expected) in cases {
            let index = simple_index(std::slice::from_ref(&pr));
            let result = match_address(
                &pr,
                &index,
                &rqa,
                to_validate,
                &SimpleIndex::new(),
                &HashMap::new(),
            );
            assert_eq!(result.map(|(_, in_dgeq)| in_dgeq), expected, "{name}");
        }
    }

    #[test]
    fn test_with_matricule_keys() {
        let keys = |list: &[&str]| list.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // RQA civic number 10 on rue a and rue b
        let rqa = simple_index(&[
            KeyedAddress {
                keys: keys(&["rue a"]),
                civic: 10,
                simple: true,
            },
            KeyedAddress {
                keys: keys(&["rue b"]),
                civic: 10,
                simple: true,
            },
        ]);
        // (label, own keys, civic, keys of the RQA addresses of the unit, expected keys)
        let cases = [
            ("no matricule", keys(&["rue x"]), 10, None, keys(&["rue x"])),
            (
                "not in the RQA on its keys",
                keys(&["rue x"]),
                10,
                Some(keys(&["rue b"])),
                keys(&["rue x", "rue b"]),
            ),
            (
                "in the RQA on its keys",
                keys(&["rue a"]),
                10,
                Some(keys(&["rue b"])),
                keys(&["rue a"]),
            ),
            (
                "doubtful without keys",
                keys(&[]),
                10,
                Some(keys(&["rue a"])),
                keys(&["rue a"]),
            ),
            (
                "other civic number",
                keys(&["rue a"]),
                12,
                Some(keys(&["rue b"])),
                keys(&["rue a", "rue b"]),
            ),
        ];
        for (label, own, civic, matricule, expected) in cases {
            assert_eq!(
                with_matricule_keys(&own, civic, &rqa, matricule.as_ref()),
                expected,
                "{label}"
            );
        }
    }
}
