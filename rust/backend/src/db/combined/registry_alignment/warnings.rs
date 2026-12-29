//! Addresses of a sector to check by hand: the sector is complete only once each one is corrected, or checked and kept
//! as it is

use std::collections::{HashMap, HashSet};

use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use shared::types::address_validation::distance_meters;

use super::civics::{rqa_civic_sql, unit_civic_sql};
use super::points::ensure_reference;
use super::sector::{in_part_sql, parts_sql, sector_key, SectorKey};
use super::tile::{alignable_units_sql, placed_rqa_sql};
use crate::db::cadastre::connection::get_full_lots_table;
use crate::db::combined::connection::get_full_combined_checked_warnings_table;
use crate::db::combined::decision_versions::{osm_version_sql, source_version_sql};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_table;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_schema as get_pr_schema,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Farthest unit with the number and street of an address where the address can belong, in meters. Chosen by us: a few
/// lots, as in the shifts along a street seen in the RQA, and not another section of the street.
const MAX_DISTANCE_M: f64 = 100.0;

/// Margin around a sector where its lots and the units near them are, in degrees: more than `MAX_DISTANCE_M` in the
/// whole of Quebec
const MARGIN_DEGREES: f64 = 0.003;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum WarningKind {
    /// The lot of the address has no unit with its number, and another lot near it has one, on the same street
    OtherLot,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum WarningSource {
    Rqa,
    Osm,
}

/// Address to check
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub kind: WarningKind,
    pub source: WarningSource,
    /// `identifiant_unique_adresse` of the RQA addresses with this point, civic number and street, sorted, or
    /// `osm_id` of the OSM node, ex: `node/123`
    pub ids: Vec<String>,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// Civic number and street name
    pub text: String,
    /// Nearest property registry unit with its number and street (`id_provinc`)
    pub unit_id: String,
}

/// Address of a point in a lot
#[derive(sqlx::FromRow)]
struct AddressPoint {
    source: WarningSource,
    ids: Vec<String>,
    lon: f64,
    lat: f64,
    /// Civic number with its suffix, ex: `12A`
    civic: String,
    street: String,
    text: String,
    /// Several ones on their common limit
    lots: Vec<String>,
}

/// Address of a property registry unit in a lot
#[derive(sqlx::FromRow)]
struct UnitAddress {
    id: String,
    lon: f64,
    lat: f64,
    /// As the one of an address, None for several ones
    civic: Option<String>,
    first_number: i32,
    last_number: i32,
    street: String,
    lots: Vec<String>,
}

impl UnitAddress {
    /// Whether the civic number is one of this address. The numbers of a range have the parity of its start, as in
    /// `matched_addresses::CivicRange`.
    fn has(&self, civic: &str) -> bool {
        if let Some(own) = &self.civic {
            return own == civic;
        }
        let digits = civic.trim_end_matches(|character: char| !character.is_ascii_digit());
        digits.parse::<i32>().is_ok_and(|number| {
            (self.first_number..=self.last_number).contains(&number)
                && (number - self.first_number) % 2 == 0
        })
    }
}

/// Warnings of a sector left to check, from south to north, None when the sector does not exist
///
/// * `municipality_code`, `name` - See `sector::sector_named`
pub async fn sector_warnings(municipality_code: i32, name: &str) -> Result<Option<Vec<Warning>>> {
    let Some(key) = sector_key(municipality_code, name).await? else {
        return Ok(None);
    };
    let has_lots: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(get_full_lots_table())
        .fetch_one(&get_shared_pool().await)
        .await?;
    if !has_lots {
        return Ok(Some(vec![]));
    }
    let (points, units) = tokio::try_join!(address_points(&key), unit_addresses(&key))?;
    without_checked(misplaced_addresses(points, &units, municipality_code))
        .await
        .map(Some)
}

/// Warnings of the addresses in the lot of another number
fn misplaced_addresses(
    points: Vec<AddressPoint>,
    units: &[UnitAddress],
    municipality_code: i32,
) -> Vec<Warning> {
    let mut by_lot: HashMap<&str, Vec<&UnitAddress>> = HashMap::new();
    let mut by_civic: HashMap<&str, Vec<&UnitAddress>> = HashMap::new();
    for unit in units {
        for lot in &unit.lots {
            by_lot.entry(lot).or_default().push(unit);
        }
        if let Some(civic) = &unit.civic {
            by_civic.entry(civic).or_default().push(unit);
        }
    }
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut key_of = |street: &str| {
        keys.entry(street.to_string())
            .or_insert_with_key(|street| street_key(street, municipality_code))
            .clone()
    };
    let mut warnings = Vec::new();
    for point in points {
        let is_in_its_lot = (point.lots.iter())
            .filter_map(|lot| by_lot.get(lot.as_str()))
            .flatten()
            .any(|unit| unit.has(&point.civic));
        if is_in_its_lot {
            continue;
        }
        let nearest = (by_civic.get(point.civic.as_str()).into_iter().flatten())
            .map(|unit| {
                (
                    distance_meters(point.lat, point.lon, unit.lat, unit.lon),
                    unit,
                )
            })
            .filter(|(distance, unit)| {
                *distance <= MAX_DISTANCE_M && key_of(&unit.street) == key_of(&point.street)
            })
            .min_by(|(a, unit_a), (b, unit_b)| {
                a.total_cmp(b).then_with(|| unit_a.id.cmp(&unit_b.id))
            });
        if let Some((_, unit)) = nearest {
            warnings.push(Warning {
                kind: WarningKind::OtherLot,
                source: point.source,
                ids: point.ids,
                lon: point.lon,
                lat: point.lat,
                text: point.text,
                unit_id: unit.id.clone(),
            });
        }
    }
    warnings
}

/// SQL of the numbers of the lots where `geog` is, as an array, empty outside any lot
///
/// * `geog` - Column, ex: `u.geog`
fn lots_sql(geog: &str) -> String {
    format!(
        "ARRAY(SELECT l.no_lot::text FROM {} l WHERE ST_Intersects(l.shape, {geog}::geometry))",
        get_full_lots_table()
    )
}

/// RQA addresses and OSM nodes of a sector which are in a lot, with a civic number and a street, from south to north
async fn address_points((code, kind, name): &SectorKey) -> Result<Vec<AddressPoint>> {
    let points = sqlx::query_as(&format!(
        "WITH {parts}, \
         rqa AS (SELECT DISTINCT identifiant_unique_adresse::text AS id, place, {civic} AS civic, \
             odonyme_recompose_normal::text AS street, \
             concat_ws(' ', numero_municipal, numero_municipal_suffixe, odonyme_recompose_normal) AS text \
             FROM ({placed}) AS placed), \
         addresses AS ( \
             SELECT 'rqa' AS source, array_agg(id ORDER BY id) AS ids, place, civic, street, text \
             FROM rqa GROUP BY place, civic, street, text \
             UNION ALL \
             SELECT DISTINCT 'osm', ARRAY[o.osm_id::text], o.geog, \
                 upper(regexp_replace(o.housenumber, '[- ]', '', 'g')), o.street::text, \
                 o.housenumber || ' ' || o.street \
             FROM parts, {osm} o WHERE {in_part} AND o.element_type = 'node' \
             AND o.housenumber ~ '^[0-9]+[- ]?[A-Za-z]?$') \
         SELECT source, ids, ST_X(place::geometry) AS lon, ST_Y(place::geometry) AS lat, civic, street, text, lots \
         FROM (SELECT addresses.*, {lots} AS lots FROM addresses \
             WHERE civic IS NOT NULL AND street IS NOT NULL) AS a \
         WHERE lots <> '{{}}' ORDER BY lat, ids, civic",
        parts = parts_sql(),
        civic = rqa_civic_sql("placed"),
        placed = placed_rqa_sql("parts, ", in_part_sql),
        osm = get_full_osm_table(),
        in_part = in_part_sql("o.geog"),
        lots = lots_sql("addresses.place"),
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(points)
}

/// Addresses with a civic number of the units in a sector and around it, which are in a lot
async fn unit_addresses((code, kind, name): &SectorKey) -> Result<Vec<UnitAddress>> {
    let lookups = format!("{}.property_registry_lookups_code", get_pr_schema());
    let units = sqlx::query_as(&format!(
        "WITH {parts}, \
         units AS (SELECT DISTINCT u.id_provinc, u.geog FROM parts JOIN ({alignable}) AS u \
             ON u.geog && ST_Expand(parts.shape, {MARGIN_DEGREES})::geography) \
         SELECT u.id_provinc::text AS id, ST_X(u.geog::geometry) AS lon, ST_Y(u.geog::geometry) AS lat, \
         {civic} AS civic, a.address_civic_number_start AS first_number, \
         GREATEST(a.address_civic_number_start, a.address_civic_number_end) AS last_number, \
         concat_ws(' ', g.descriptio, l.descriptio, a.address_street_name, o.descriptio) AS street, u.lots \
         FROM (SELECT units.*, {lots} AS lots FROM units) AS u \
         JOIN {addresses} a ON a.id_provinc = u.id_provinc \
         LEFT JOIN {lookups}_generique_adresse g ON g.code = a.code_generique_adresse \
         LEFT JOIN {lookups}_lien_adresse l ON l.code = a.code_lien_adresse \
         LEFT JOIN {lookups}_orientation_adresse o ON o.code = a.code_orientation_adresse \
         WHERE u.lots <> '{{}}' AND a.address_civic_number_start > 0",
        parts = parts_sql(),
        alignable = alignable_units_sql(),
        civic = unit_civic_sql("a"),
        lots = lots_sql("units.geog"),
        addresses = get_full_pr_addresses_table(),
    ))
    .bind(code)
    .bind(kind)
    .bind(name)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(units)
}

/// SQL of the current version of an address (see `decision_versions`), null when it no longer exists
///
/// * `a` - Alias of a table with the id of the address in `osm_id`, whatever its source
fn version_sql(source: WarningSource, a: &str) -> String {
    match source {
        WarningSource::Rqa => source_version_sql("'rqa'", &format!("{a}.osm_id")),
        WarningSource::Osm => osm_version_sql(a),
    }
}

/// Leave out the warnings checked by hand, unless one of their addresses changed since
async fn without_checked(warnings: Vec<Warning>) -> Result<Vec<Warning>> {
    let mut checked: HashSet<(WarningKind, WarningSource, String)> = HashSet::new();
    for source in [WarningSource::Rqa, WarningSource::Osm] {
        let ids: Vec<&String> = (warnings.iter())
            .filter(|warning| warning.source == source)
            .flat_map(|warning| &warning.ids)
            .collect();
        let rows: Vec<(WarningKind, String)> = sqlx::query_as(&format!(
            "SELECT kind, osm_id FROM (SELECT kind::text, source_id::text AS osm_id, source_version FROM {} \
                 WHERE source = $1 AND source_id IN (SELECT unnest($2::text[]))) AS a \
             WHERE source_version = {}",
            get_full_combined_checked_warnings_table(),
            version_sql(source, "a")
        ))
        .bind(source)
        .bind(ids)
        .fetch_all(&get_shared_pool().await)
        .await?;
        checked.extend(rows.into_iter().map(|(kind, id)| (kind, source, id)));
    }
    let is_checked = |warning: &Warning| {
        (warning.ids.iter()).all(|id| checked.contains(&(warning.kind, warning.source, id.clone())))
    };
    Ok(warnings
        .into_iter()
        .filter(|warning| !is_checked(warning))
        .collect())
}

/// Mark a warning as checked by hand, its addresses being kept as they are, or as to check again
///
/// * `ids` - See `Warning::ids`
/// * `reference` - Whether the property registry read is the reference one (see
///   `property_registry::connection::is_reference`)
///
/// # Errors
///
/// When the property registry is a copy, where nothing is written, or when an address to mark as checked is unknown
pub async fn check_warning(
    kind: WarningKind,
    source: WarningSource,
    ids: &[String],
    checked: bool,
    reference: bool,
) -> Result<()> {
    ensure_reference(reference)?;
    ensure!(!ids.is_empty(), "Warning without address");
    let table = get_full_combined_checked_warnings_table();
    let pool = get_shared_pool().await;
    if !checked {
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE kind = $1 AND source = $2 AND source_id IN (SELECT unnest($3::text[]))"
        ))
        .bind(kind)
        .bind(source)
        .bind(ids)
        .execute(&pool)
        .await?;
        return Ok(());
    }
    let mut transaction = pool.begin().await?;
    let saved = sqlx::query(&format!(
        "INSERT INTO {table} (kind, source, source_id, source_version) \
         SELECT $1, $2, osm_id, version \
         FROM (SELECT a.osm_id, {} AS version FROM (SELECT DISTINCT unnest($3::text[]) AS osm_id) AS a) AS v \
         WHERE version IS NOT NULL \
         ON CONFLICT (kind, source, source_id) DO UPDATE SET source_version = EXCLUDED.source_version",
        version_sql(source, "a")
    ))
    .bind(kind)
    .bind(source)
    .bind(ids)
    .execute(&mut *transaction)
    .await?;
    ensure!(
        saved.rows_affected() == ids.len() as u64,
        "Address not found"
    );
    transaction.commit().await?;
    Ok(())
}
