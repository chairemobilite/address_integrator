//! Download the OSM address interpolation lines of a municipality (ways tagged `addr:interpolation`) from
//! Overpass and store them in the OSM address interpolations table. A line stands for the civic numbers between
//! those of its nodes, without their real position: its nodes are not stored as addresses (see `store_addresses`).

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::{Postgres, QueryBuilder, Transaction};
use std::collections::{HashMap, HashSet};

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_address_interpolations_table;
use crate::db::openstreetmap::municipality_polygon::{
    municipality_outer_rings, overpass_poly, points_in_municipality,
};
use crate::db::openstreetmap::streets_import::{fetch_overpass, overpass_client, Bounds};

/// Timeout of the Overpass request, the one of the addresses query
const INTERPOLATIONS_TIMEOUT_SECONDS: u64 = 90;
/// Lines per insert query
const INTERPOLATIONS_BATCH_SIZE: usize = 1000;

/// An OSM address interpolation line
#[derive(Debug, PartialEq)]
pub struct OsmInterpolation {
    pub element_id: i64,
    /// Value of the `addr:interpolation` tag, e.g. `odd`, `even` or `all`
    pub interpolation: String,
    /// Ids of the nodes of the line, in its order
    pub node_ids: Vec<i64>,
    /// `addr:housenumber` of each node, in the order of `node_ids`, none for a node without one
    pub housenumbers: Vec<Option<String>>,
    /// `addr:street` of the first node having one
    pub street: Option<String>,
    /// WKT LineString of the line
    pub wkt: String,
    /// Mean of the points of the line, to keep the line in the municipality containing it
    pub center: (f64, f64),
}

/// Overpass query of the address interpolation lines within any of the rings of `(lon, lat)` points, with their
/// node ids and geometry, then the tags of their nodes having a housenumber
///
/// * `rings` - Outer rings of the municipality boundary
pub fn build_interpolations_query_by_polygons(rings: &[Vec<(f64, f64)>]) -> String {
    let ways: String = rings
        .iter()
        .map(|ring| {
            format!(
                "  way(poly:\"{}\")[\"addr:interpolation\"];\n",
                overpass_poly(ring)
            )
        })
        .collect();
    format!(
        "[out:json][timeout:{INTERPOLATIONS_TIMEOUT_SECONDS}];\n(\n{ways})->.lines;\n.lines out body geom;\n\
         node(w.lines)[\"addr:housenumber\"];\nout tags;"
    )
}

/// Address interpolation lines of an Overpass response of `build_interpolations_query_by_polygons`; the ways
/// with less than 2 points are skipped
///
/// * `response` - Overpass JSON response
pub fn parse_interpolations(response: &Value) -> Result<Vec<OsmInterpolation>> {
    let elements = response["elements"]
        .as_array()
        .context("No elements in the Overpass response")?;
    let node_tags: HashMap<i64, &Value> = elements
        .iter()
        .filter(|element| element["type"] == "node")
        .filter_map(|node| Some((node["id"].as_i64()?, &node["tags"])))
        .collect();
    Ok(elements
        .iter()
        .filter(|element| element["type"] == "way")
        .filter_map(|way| interpolation(way, &node_tags))
        .collect())
}

/// Address interpolation line of an Overpass way, `None` without id, `addr:interpolation` tag or 2 points
///
/// * `way` - Way of the Overpass response
/// * `node_tags` - Tags of the nodes of the response, by node id
fn interpolation(way: &Value, node_tags: &HashMap<i64, &Value>) -> Option<OsmInterpolation> {
    let points: Vec<(f64, f64)> = way["geometry"]
        .as_array()?
        .iter()
        .filter_map(|point| Some((point["lon"].as_f64()?, point["lat"].as_f64()?)))
        .collect();
    if points.len() < 2 {
        return None;
    }
    let count = points.len() as f64;
    let center = points.iter().fold((0.0, 0.0), |(x, y), (lon, lat)| {
        (x + lon / count, y + lat / count)
    });
    let coordinates: Vec<String> = points
        .iter()
        .map(|(lon, lat)| format!("{lon} {lat}"))
        .collect();
    let node_ids: Vec<i64> = way["nodes"]
        .as_array()?
        .iter()
        .filter_map(Value::as_i64)
        .collect();
    let tag = |id: &i64, key: &str| -> Option<String> {
        Some(node_tags.get(id)?[key].as_str()?.to_string())
    };
    Some(OsmInterpolation {
        element_id: way["id"].as_i64()?,
        interpolation: way["tags"]["addr:interpolation"].as_str()?.to_string(),
        housenumbers: node_ids
            .iter()
            .map(|id| tag(id, "addr:housenumber"))
            .collect(),
        street: node_ids.iter().find_map(|id| tag(id, "addr:street")),
        node_ids,
        wkt: format!("LINESTRING({})", coordinates.join(", ")),
        center,
    })
}

/// Download the OSM address interpolation lines of a municipality, within its boundary of our database, and
/// replace its lines in one transaction
///
/// * `municipality_code` - Municipality of the lines
///
/// Returns the number of lines stored.
pub async fn replace_osm_interpolations(municipality_code: i32) -> Result<usize> {
    let client = overpass_client(INTERPOLATIONS_TIMEOUT_SECONDS)?;
    let query =
        build_interpolations_query_by_polygons(&municipality_outer_rings(municipality_code).await?);
    let response: Value = serde_json::from_str(&fetch_overpass(&client, &query).await?)
        .context("Invalid Overpass response")?;
    let interpolations = parse_interpolations(&response)?;
    let pool = get_shared_pool().await;
    let mut transaction = pool.begin().await?;
    let stored =
        store_interpolations(&mut transaction, municipality_code, &interpolations, None).await?;
    transaction.commit().await?;
    Ok(stored)
}

/// Replace the OSM address interpolation lines of a municipality, all of them or those with a node within the
/// bounds, by the lines whose center is within the municipality. The OSM API returns the ways with a node within
/// the bounds only (see `osm_api`): a stored line crossing the bounds between two of its nodes is not downloaded,
/// and is kept.
///
/// * `transaction` - Transaction of the replacement
/// * `municipality_code` - Municipality of the lines
/// * `interpolations` - Downloaded lines, of any municipality
/// * `bounds` - Bounds of the downloaded area, `None` for the whole municipality
///
/// Returns the number of lines stored.
pub async fn store_interpolations(
    transaction: &mut Transaction<'_, Postgres>,
    municipality_code: i32,
    interpolations: &[OsmInterpolation],
    bounds: Option<Bounds>,
) -> Result<usize> {
    // The rings sent to Overpass are buffered and have no holes
    let centers: Vec<(f64, f64)> = interpolations.iter().map(|line| line.center).collect();
    let inside = points_in_municipality(&centers, municipality_code).await?;
    let interpolations: Vec<&OsmInterpolation> = interpolations
        .iter()
        .zip(inside)
        .filter_map(|(line, inside)| inside.then_some(line))
        .collect();

    let table = get_full_address_interpolations_table();
    let [west, south, east, north] = bounds.map_or([None; 4], |b| b.map(Some));
    sqlx::query(&format!(
        "DELETE FROM {table} WHERE municipality_code = $1 AND ($2::float8 IS NULL OR ( \
             geog && ST_MakeEnvelope($2, $3, $4, $5, 4326)::geography AND EXISTS ( \
             SELECT 1 FROM ST_DumpPoints(geog::geometry) AS node \
             WHERE node.geom && ST_MakeEnvelope($2, $3, $4, $5, 4326))))"
    ))
    .bind(municipality_code)
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .execute(&mut **transaction)
    .await?;
    for batch in interpolations.chunks(INTERPOLATIONS_BATCH_SIZE) {
        let mut insert = QueryBuilder::<Postgres>::new(format!(
            "INSERT INTO {table} (osm_id, element_id, municipality_code, interpolation, node_ids, housenumbers, \
             street, geog) "
        ));
        insert.push_values(batch, |mut row, line| {
            row.push_bind(format!("way/{}", line.element_id))
                .push_bind(line.element_id)
                .push_bind(municipality_code)
                .push_bind(&line.interpolation)
                .push_bind(&line.node_ids)
                .push_bind(&line.housenumbers)
                .push_bind(&line.street)
                .push("ST_GeomFromText(")
                .push_bind_unseparated(&line.wkt)
                .push_unseparated(", 4326)::geography");
        });
        // A line on a boundary moved to this municipality since the last import
        insert.push(
            " ON CONFLICT (osm_id) DO UPDATE SET municipality_code = EXCLUDED.municipality_code, \
             interpolation = EXCLUDED.interpolation, node_ids = EXCLUDED.node_ids, \
             housenumbers = EXCLUDED.housenumbers, street = EXCLUDED.street, geog = EXCLUDED.geog",
        );
        insert.build().execute(&mut **transaction).await?;
    }
    Ok(interpolations.len())
}

/// The ids among `node_ids` of the nodes of a stored address interpolation line, of any municipality (a line near
/// a boundary can have nodes in the neighbour municipality)
///
/// * `transaction` - Transaction of the replacement, having the lines just stored
/// * `node_ids` - Ids of OSM nodes
pub async fn interpolation_node_ids(
    transaction: &mut Transaction<'_, Postgres>,
    node_ids: &[i64],
) -> Result<HashSet<i64>> {
    let ids: Vec<i64> = sqlx::query_scalar(&format!(
        "SELECT DISTINCT node_id FROM {}, unnest(node_ids) AS node_id \
         WHERE node_id IN (SELECT unnest($1::bigint[]))",
        get_full_address_interpolations_table()
    ))
    .bind(node_ids)
    .fetch_all(&mut **transaction)
    .await?;
    Ok(ids.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_build_interpolations_query_by_polygons() {
        let query = build_interpolations_query_by_polygons(&[
            vec![(-61.9, 47.3), (-61.8, 47.4), (-61.9, 47.3)],
            vec![(-62.0, 47.5), (-62.1, 47.6), (-62.0, 47.5)],
        ]);
        assert_eq!(query.matches("[\"addr:interpolation\"];").count(), 2);
        assert!(
            query.contains("way(poly:\"47.5 -62 47.6 -62.1 47.5 -62\")[\"addr:interpolation\"];")
        );
        assert!(query.contains(".lines out body geom;"));
        assert!(query.ends_with("node(w.lines)[\"addr:housenumber\"];\nout tags;"));
    }

    #[test]
    fn test_parse_interpolations() {
        let line = json!([{"lat": 0.0, "lon": 0.0}, {"lat": 2.0, "lon": 4.0}]);
        let response = json!({"elements": [
            {"type": "way", "id": 10, "nodes": [1, 2], "geometry": line, "tags": {"addr:interpolation": "odd"}},
            // A single point
            {"type": "way", "id": 11, "nodes": [1], "geometry": [{"lat": 0.0, "lon": 0.0}],
             "tags": {"addr:interpolation": "even"}},
            // No addr:interpolation tag
            {"type": "way", "id": 12, "nodes": [1, 2], "geometry": line, "tags": {"highway": "path"}},
            {"type": "node", "id": 2, "tags": {"addr:housenumber": "9", "addr:street": "Rue A"}},
        ]});
        assert_eq!(
            parse_interpolations(&response).unwrap(),
            vec![OsmInterpolation {
                element_id: 10,
                interpolation: "odd".to_string(),
                node_ids: vec![1, 2],
                housenumbers: vec![None, Some("9".to_string())],
                street: Some("Rue A".to_string()),
                wkt: "LINESTRING(0 0, 4 2)".to_string(),
                center: (2.0, 1.0),
            }]
        );
    }
}
