//! Lots of an area with their owners. The most recent cadastre has no owners: they come from the former one, by lot
//! number, or for a lot with a new number, from the former lots it replaces.

use std::collections::BTreeSet;

use anyhow::{Context, Result};
use serde::Serialize;
use sqlx::Row;

use super::connection::{get_full_former_lots_table, get_full_lots_table};
use crate::db::get_shared_pool;

/// Bounds in WGS84 degrees: west, south, east, north
pub type Bounds = [f64; 4];

/// Smallest part of the smaller of a new lot and a former one covered by the other, for the new lot to replace the
/// former one. Chosen by us: a divided or merged lot covers all of it, and a neighbour whose limit was measured again
/// a few percents at most.
const MIN_SHARED_AREA: f64 = 0.5;

/// Tolerance of the simplified shapes, in degrees: about 10 cm, less than a pixel at zoom 20
const SHAPE_TOLERANCE: f64 = 1e-6;

/// Lot compared with the former cadastre
#[derive(Clone, Copy, Debug, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum LotState {
    /// In both, or without former cadastre to compare
    Current,
    /// Its number is not in the former cadastre
    New,
    /// Former lot whose number no longer exists
    Gone,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Lot {
    pub number: String,
    /// Coordinates of a GeoJSON MultiPolygon, in WGS84 degrees
    pub shape: serde_json::Value,
    /// Names of the owners in the former cadastre
    pub owners: Vec<String>,
    pub state: LotState,
}

/// Lots whose bounding box intersects these bounds, with their whole shape. None without cadastre in the database.
pub async fn lots_in_bounds([west, south, east, north]: Bounds) -> Result<Option<Vec<Lot>>> {
    let pool = get_shared_pool().await;
    let (lots, former_lots) = (get_full_lots_table(), get_full_former_lots_table());
    let (has_lots, has_former_lots): (bool, bool) =
        sqlx::query_as("SELECT to_regclass($1) IS NOT NULL, to_regclass($2) IS NOT NULL")
            .bind(&lots)
            .bind(&former_lots)
            .fetch_one(&pool)
            .await?;
    if !has_lots {
        return Ok(None);
    }
    let query = if has_former_lots {
        compared_lots_sql(&lots, &former_lots)
    } else {
        format!(
            "SELECT no_lot, shape, 'current' AS state, ARRAY[]::text[] AS owners \
             FROM {lots}, area WHERE shape && area.bounds"
        )
    };
    let rows = sqlx::query(&format!(
        "WITH area AS (SELECT ST_MakeEnvelope($1, $2, $3, $4, 4326) AS bounds) \
         SELECT no_lot::text, state, owners, \
         ST_AsGeoJSON(ST_Multi(ST_SimplifyPreserveTopology(shape, {SHAPE_TOLERANCE})), 7) AS shape \
         FROM ({query}) AS l"
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .fetch_all(&pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            let mut shape: serde_json::Value = serde_json::from_str(row.get("shape"))
                .context("Invalid GeoJSON of the shape of a lot")?;
            Ok(Lot {
                number: row.get("no_lot"),
                shape: shape["coordinates"].take(),
                owners: owner_names(row.get("owners")),
                state: row.get("state"),
            })
        })
        .collect::<Result<_>>()
        .map(Some)
}

/// SQL of the lots of the `area` CTE and of the former ones which no longer exist, with their `state` and the `owners`
/// texts of the former lots with the same number, or replaced by the lot
fn compared_lots_sql(lots: &str, former_lots: &str) -> String {
    format!(
        "SELECT l.no_lot, l.shape, CASE WHEN is_known THEN 'current' ELSE 'new' END AS state, \
         CASE WHEN is_known \
         THEN ARRAY(SELECT f.proprios FROM {former_lots} f \
             WHERE f.no_lot = l.no_lot AND f.proprios IS NOT NULL) \
         ELSE ARRAY(SELECT f.proprios FROM {former_lots} f \
             WHERE f.shape && l.shape AND f.proprios IS NOT NULL \
             AND ST_Area(ST_Intersection(ST_MakeValid(f.shape), ST_MakeValid(l.shape))) \
                 >= {MIN_SHARED_AREA} * LEAST(ST_Area(f.shape), ST_Area(l.shape)) \
             ORDER BY f.no_lot) END AS owners \
         FROM (SELECT no_lot, shape, EXISTS ( \
             SELECT 1 FROM {former_lots} f WHERE f.no_lot = {lots}.no_lot) AS is_known \
             FROM {lots}, area WHERE shape && area.bounds) AS l \
         UNION ALL \
         SELECT f.no_lot, f.shape, 'gone', array_remove(ARRAY[f.proprios], NULL) \
         FROM {former_lots} f, area \
         WHERE f.shape && area.bounds AND NOT EXISTS (SELECT 1 FROM {lots} l WHERE l.no_lot = f.no_lot)"
    )
}

/// Distinct lot numbers of a list of the RQA, sorted and written as in the cadastre
///
/// * `list` - Numbers separated by `,` or `;`, ex: `1234567,234568,` for `1 234 567` and `234 568`
pub fn listed_lot_numbers(list: &str) -> Vec<String> {
    list.split([',', ';'])
        .map(str::trim)
        .filter(|number| !number.is_empty())
        .map(|number| {
            if !number.bytes().all(|byte| byte.is_ascii_digit()) {
                return number.to_string();
            }
            let mut spaced = String::new();
            for (index, digit) in number.chars().enumerate() {
                if index > 0 && (number.len() - index) % 3 == 0 {
                    spaced.push(' ');
                }
                spaced.push(digit);
            }
            spaced
        })
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// Distinct names of owners texts, in the order of the texts
///
/// * `texts` - Names separated by `|`, ex: `Name A|Name B`
fn owner_names(texts: Vec<String>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in texts.iter().flat_map(|text| text.split('|')).map(str::trim) {
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_listed_lot_numbers() {
        // (description, list, expected)
        let cases: [(&str, &str, &[&str]); 5] = [
            ("empty", "", &[]),
            ("one", "1234567", &["1 234 567"]),
            (
                "several, with an ending separator",
                "2234567, 1234567,",
                &["1 234 567", "2 234 567"],
            ),
            (
                "semicolon, and the same number twice",
                "1234567;1234567",
                &["1 234 567"],
            ),
            (
                "other lengths",
                "567,12345,PC-19088",
                &["12 345", "567", "PC-19088"],
            ),
        ];
        for (description, list, expected) in cases {
            assert_eq!(listed_lot_numbers(list), expected, "{description}");
        }
    }

    #[test]
    fn test_owner_names() {
        // (description, texts, expected)
        let cases: [(&str, &[&str], &[&str]); 5] = [
            ("no text", &[], &[]),
            ("empty text", &["", " | "], &[]),
            ("one owner", &["Name A"], &["Name A"]),
            (
                "spaces around the names",
                &[" Name B | Name A"],
                &["Name B", "Name A"],
            ),
            (
                "same owner in several texts",
                &["Name A|Name B", "Name B|Name C|Name A"],
                &["Name A", "Name B", "Name C"],
            ),
        ];
        for (description, texts, expected) in cases {
            let texts = texts.iter().map(|text| text.to_string()).collect();
            assert_eq!(owner_names(texts), expected, "{description}");
        }
    }
}
