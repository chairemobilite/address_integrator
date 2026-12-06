//! Download the OSM buildings of a municipality from Overpass, with the number of entrance nodes on
//! their outline, and store them in the OSM buildings table. An address within a building having an
//! entrance is placed on the entrance, otherwise it is added as a node.

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::{Postgres, QueryBuilder, Transaction};
use std::collections::HashSet;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_buildings_table;
use crate::db::openstreetmap::municipality_polygon::{
    municipality_outer_rings, overpass_poly, points_in_municipality,
};
use crate::db::openstreetmap::streets_import::{fetch_overpass, overpass_client, Bounds};

/// Timeout of the Overpass request, the buildings of a city being many more than its streets
const BUILDINGS_TIMEOUT_SECONDS: u64 = 300;
/// Buildings per insert query
const BUILDINGS_BATCH_SIZE: usize = 1000;
/// Tags of an entrance node, as in the addresses import
pub(crate) const ENTRANCE_TAGS: [&str; 2] = ["entrance", "routing:entrance"];

/// An OSM building way
#[derive(Debug, PartialEq)]
pub struct OsmBuilding {
    pub element_id: i64,
    /// Value of the `building` tag
    pub building: String,
    /// Nodes of the outline tagged as an entrance, the closing node counted once
    pub entrance_count: i32,
    /// WKT Polygon of the closed outline
    pub wkt: String,
    /// Mean of the outline points, to keep the building in the municipality containing it
    pub center: (f64, f64),
}

/// Overpass query of the building ways within any of the rings of `(lon, lat)` points, with their
/// node ids and geometry, then the ids of their entrance nodes
///
/// * `rings` - Outer rings of the municipality boundary
pub fn build_buildings_query_by_polygons(rings: &[Vec<(f64, f64)>]) -> String {
    let ways: String = rings
        .iter()
        .map(|ring| format!("  way(poly:\"{}\")[\"building\"];\n", overpass_poly(ring)))
        .collect();
    let entrances: String = ENTRANCE_TAGS
        .iter()
        .map(|tag| format!("  node(w.buildings)[\"{tag}\"];\n"))
        .collect();
    format!(
        "[out:json][timeout:{BUILDINGS_TIMEOUT_SECONDS}];\n(\n{ways})->.buildings;\n.buildings out body geom;\n(\n{entrances});\nout ids;"
    )
}

/// Buildings of an Overpass response of `build_buildings_query_by_polygons`; the ways without a
/// closed outline of at least 4 points are skipped
///
/// * `response` - Overpass JSON response
pub fn parse_buildings(response: &str) -> Result<Vec<OsmBuilding>> {
    let json: Value = serde_json::from_str(response).context("Invalid Overpass response")?;
    let elements = json["elements"]
        .as_array()
        .context("No elements in the Overpass response")?;
    let entrance_ids: HashSet<i64> = elements
        .iter()
        .filter(|element| element["type"] == "node")
        .filter_map(|element| element["id"].as_i64())
        .collect();
    Ok(elements
        .iter()
        .filter(|element| element["type"] == "way")
        .filter_map(|way| building(way, &entrance_ids))
        .collect())
}

/// Building of an Overpass way, `None` without id, `building` tag or closed outline
fn building(way: &Value, entrance_ids: &HashSet<i64>) -> Option<OsmBuilding> {
    let points: Vec<(f64, f64)> = way["geometry"]
        .as_array()?
        .iter()
        .filter_map(|point| Some((point["lon"].as_f64()?, point["lat"].as_f64()?)))
        .collect();
    if points.len() < 4 || points.first() != points.last() {
        return None;
    }
    let nodes: HashSet<i64> = way["nodes"]
        .as_array()?
        .iter()
        .filter_map(Value::as_i64)
        .collect();
    let outline = &points[..points.len() - 1];
    let count = outline.len() as f64;
    let center = outline.iter().fold((0.0, 0.0), |(x, y), (lon, lat)| {
        (x + lon / count, y + lat / count)
    });
    let coordinates: Vec<String> = points
        .iter()
        .map(|(lon, lat)| format!("{lon} {lat}"))
        .collect();
    Some(OsmBuilding {
        element_id: way["id"].as_i64()?,
        building: way["tags"]["building"].as_str()?.to_string(),
        entrance_count: nodes.intersection(entrance_ids).count() as i32,
        wkt: format!("POLYGON(({}))", coordinates.join(", ")),
        center,
    })
}

/// Download the OSM buildings of a municipality, within its boundary of our database, and replace
/// its buildings in one transaction
///
/// * `municipality_code` - Municipality of the buildings
///
/// Returns the number of buildings stored.
pub async fn replace_osm_buildings(municipality_code: i32) -> Result<usize> {
    let client = overpass_client(BUILDINGS_TIMEOUT_SECONDS)?;
    let query =
        build_buildings_query_by_polygons(&municipality_outer_rings(municipality_code).await?);
    let buildings = parse_buildings(&fetch_overpass(&client, &query).await?)?;
    let pool = get_shared_pool().await;
    let mut transaction = pool.begin().await?;
    let stored = store_buildings(&mut transaction, municipality_code, &buildings, None).await?;
    transaction.commit().await?;
    Ok(stored)
}

/// Replace the OSM buildings of a municipality, all of them or those with a node within the bounds, by the
/// buildings whose center is within the municipality. The OSM API returns the ways with a node within the
/// bounds only (see `osm_api`): a stored building crossing the bounds between two of its nodes is not
/// downloaded, and is kept.
///
/// * `transaction` - Transaction of the replacement
/// * `municipality_code` - Municipality of the buildings
/// * `buildings` - Downloaded buildings, of any municipality
/// * `bounds` - Bounds of the downloaded area, `None` for the whole municipality
///
/// Returns the number of buildings stored.
pub async fn store_buildings(
    transaction: &mut Transaction<'_, Postgres>,
    municipality_code: i32,
    buildings: &[OsmBuilding],
    bounds: Option<Bounds>,
) -> Result<usize> {
    // The rings sent to Overpass are buffered and have no holes
    let centers: Vec<(f64, f64)> = buildings.iter().map(|b| b.center).collect();
    let inside = points_in_municipality(&centers, municipality_code).await?;
    let buildings: Vec<&OsmBuilding> = buildings
        .iter()
        .zip(inside)
        .filter_map(|(building, inside)| inside.then_some(building))
        .collect();

    let table = get_full_buildings_table();
    let [west, south, east, north] = bounds.map_or([None; 4], |b| b.map(Some));
    // The bounding boxes are compared first, with the spatial index, before the nodes of each building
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
    for batch in buildings.chunks(BUILDINGS_BATCH_SIZE) {
        let mut insert = QueryBuilder::<Postgres>::new(format!(
            "INSERT INTO {table} (osm_id, element_type, element_id, municipality_code, building, \
             entrance_count, geog) "
        ));
        insert.push_values(batch, |mut row, building| {
            row.push_bind(format!("way/{}", building.element_id))
                .push_bind("way")
                .push_bind(building.element_id)
                .push_bind(municipality_code)
                .push_bind(&building.building)
                .push_bind(building.entrance_count)
                .push("ST_Multi(ST_GeomFromText(")
                .push_bind_unseparated(&building.wkt)
                .push_unseparated(", 4326))::geography");
        });
        // A building on a boundary moved to this municipality since the last import
        insert.push(
            " ON CONFLICT (osm_id) DO UPDATE SET municipality_code = EXCLUDED.municipality_code, \
             building = EXCLUDED.building, entrance_count = EXCLUDED.entrance_count, geog = EXCLUDED.geog",
        );
        insert.build().execute(&mut **transaction).await?;
    }
    Ok(buildings.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_build_buildings_query_by_polygons() {
        let query = build_buildings_query_by_polygons(&[
            vec![(-61.9, 47.3), (-61.8, 47.4), (-61.9, 47.3)],
            vec![(-62.0, 47.5), (-62.1, 47.6), (-62.0, 47.5)],
        ]);
        assert_eq!(query.matches("[\"building\"];").count(), 2);
        assert!(query.contains("way(poly:\"47.5 -62 47.6 -62.1 47.5 -62\")[\"building\"];"));
        assert!(query.contains("node(w.buildings)[\"routing:entrance\"];"));
        assert!(query.ends_with("out ids;"));
    }

    #[test]
    fn test_parse_buildings() {
        let square = json!([
            {"lat": 0.0, "lon": 0.0}, {"lat": 0.0, "lon": 2.0}, {"lat": 2.0, "lon": 2.0},
            {"lat": 2.0, "lon": 0.0}, {"lat": 0.0, "lon": 0.0}
        ]);
        let response = json!({"elements": [
            // Closed outline with 1 entrance node (node 2), the closing node 1 counted once
            {"type": "way", "id": 10, "nodes": [1, 2, 3, 4, 1], "geometry": square, "tags": {"building": "house"}},
            // Not closed
            {"type": "way", "id": 11, "nodes": [1, 2, 3], "geometry": [
                {"lat": 0.0, "lon": 0.0}, {"lat": 0.0, "lon": 2.0}, {"lat": 2.0, "lon": 2.0}
            ], "tags": {"building": "yes"}},
            // No building tag
            {"type": "way", "id": 12, "nodes": [1, 2, 3, 4, 1], "geometry": square, "tags": {}},
            {"type": "node", "id": 2},
        ]})
        .to_string();
        assert_eq!(
            parse_buildings(&response).unwrap(),
            vec![OsmBuilding {
                element_id: 10,
                building: "house".to_string(),
                entrance_count: 1,
                wkt: "POLYGON((0 0, 2 0, 2 2, 0 2, 0 0))".to_string(),
                center: (1.0, 1.0),
            }]
        );
    }
}
