//! Overpass streets queries by the municipality boundaries of our database (Données Québec), instead of
//! the OSM `admin_level=8` boundaries, which are not all corrected yet.

use anyhow::Result;
use sqlx::Row;

use super::streets_import::OsmStreet;
use crate::db::get_shared_pool;
use crate::db::quebec_municipalities::connection::get_full_municipalities_table;

/// `highway` values of the downloaded streets
pub const STREET_HIGHWAYS: &str = "motorway|motorway_link|trunk|trunk_link|primary|primary_link|tertiary|tertiary_link|secondary|secondary_link|residential|unclassified|service|track|construction|pedestrian|living_street";

/// Buffer around the municipality boundary sent to Overpass, in meters. It is larger than the
/// simplification tolerance, so the simplified rings still contain the whole municipality.
const RING_BUFFER_METERS: f64 = 50.0;
/// Simplification tolerance of the rings sent to Overpass, in degrees (about 15 to 22 m in Quebec)
const RING_SIMPLIFY_DEGREES: f64 = 0.0002;

/// Simplified outer rings, as `(lon, lat)` points, of the buffered municipality boundary: one per
/// polygon of the multipolygon. Overpass `poly` filters have no holes, so the streets in the holes
/// (enclaved municipalities, like Westmount in Montréal) must be removed with
/// `keep_streets_in_municipality`. Fails when the municipality has no boundary.
pub async fn municipality_outer_rings(municipality_code: i32) -> Result<Vec<Vec<(f64, f64)>>> {
    let pool = get_shared_pool(None).await;
    let query = format!(
        r#"
        SELECT ST_AsGeoJSON(ST_ExteriorRing(polygon.geom), 6)::json -> 'coordinates' AS ring
        FROM {}, ST_Dump(ST_SimplifyPreserveTopology(ST_Buffer(geog, $2)::geometry, $3)) AS polygon
        WHERE code_int = $1
        "#,
        get_full_municipalities_table()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(RING_BUFFER_METERS)
        .bind(RING_SIMPLIFY_DEGREES)
        .fetch_all(&pool)
        .await?;
    if rows.is_empty() {
        return Err(anyhow::anyhow!(
            "Municipality {} has no boundary",
            municipality_code
        ));
    }
    rows.iter()
        .map(|row| {
            let points: Vec<[f64; 2]> = serde_json::from_value(row.get("ring"))?;
            Ok(points.into_iter().map(|[lon, lat]| (lon, lat)).collect())
        })
        .collect()
}

/// Overpass `poly` filter value of a ring of `(lon, lat)` points: `"lat lon lat lon ..."`
pub fn overpass_poly(ring: &[(f64, f64)]) -> String {
    ring.iter()
        .map(|(lon, lat)| format!("{} {}", lat, lon))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Overpass query of the named streets crossing any of the rings of `(lon, lat)` points
pub fn build_streets_query_by_polygons(rings: &[Vec<(f64, f64)>]) -> String {
    let ways: String = rings
        .iter()
        .map(|ring| {
            format!(
                "  way(poly:\"{}\")[\"highway\"~\"{}\"][\"name\"];\n",
                overpass_poly(ring),
                STREET_HIGHWAYS
            )
        })
        .collect();
    // `out geom` gives the coordinates of each way, without a recursion on its member nodes
    format!("[out:json][timeout:90];\n(\n{});\nout geom;", ways)
}

/// Overpass query of the entrance nodes with an address within any of the rings of `(lon, lat)` points
pub fn build_addresses_query_by_polygons(rings: &[Vec<(f64, f64)>]) -> String {
    let nodes: String = rings
        .iter()
        .flat_map(|ring| {
            let poly = overpass_poly(ring);
            ["entrance", "routing:entrance"].map(|tag| {
                format!(
                    "  node(poly:\"{poly}\")[\"{tag}\"][\"addr:housenumber\"][\"addr:street\"];\n"
                )
            })
        })
        .collect();
    format!("[out:json][timeout:90];\n(\n{});\nout body;", nodes)
}

/// Whether each `(lon, lat)` point is within the exact municipality boundary, holes included
pub async fn points_in_municipality(
    points: &[(f64, f64)],
    municipality_code: i32,
) -> Result<Vec<bool>> {
    let (lons, lats): (Vec<f64>, Vec<f64>) = points.iter().copied().unzip();
    let pool = get_shared_pool(None).await;
    let query = format!(
        r#"
        SELECT COALESCE(array_agg(ST_Covers(m.geog::geometry, ST_Point(p.lon, p.lat, 4326)) ORDER BY p.index),
            '{{}}') AS inside
        FROM {} m, unnest($2::float8[], $3::float8[]) WITH ORDINALITY AS p(lon, lat, index)
        WHERE m.code_int = $1
        "#,
        get_full_municipalities_table()
    );
    let row = sqlx::query(&query)
        .bind(municipality_code)
        .bind(&lons)
        .bind(&lats)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("inside"))
}

/// Keep the streets with at least half of their length within the exact municipality boundary, holes
/// included. A way crossing a boundary thus belongs to a single municipality, as required by the
/// unique `osm_id` of the OSM streets table, and the ways only touching the boundary are left to
/// their neighbor municipality.
pub async fn keep_streets_in_municipality(
    streets: Vec<OsmStreet>,
    municipality_code: i32,
) -> Result<Vec<OsmStreet>> {
    let wkts: Vec<Option<&str>> = streets.iter().map(|s| s.wkt.as_deref()).collect();
    let pool = get_shared_pool(None).await;
    let query = format!(
        r#"
        SELECT array_agg(way.index - 1) AS indexes
        FROM {} m, unnest($2::text[]) WITH ORDINALITY AS way(wkt, index)
        CROSS JOIN LATERAL (SELECT ST_GeomFromText(way.wkt, 4326) AS geom) AS line
        WHERE m.code_int = $1
            AND ST_Intersects(m.geog::geometry, line.geom)
            AND ST_Length(ST_Intersection(m.geog::geometry, line.geom)::geography)
                >= ST_Length(line.geom::geography) / 2
        "#,
        get_full_municipalities_table()
    );
    let row = sqlx::query(&query)
        .bind(municipality_code)
        .bind(&wkts)
        .fetch_one(&pool)
        .await?;
    let indexes: Vec<i64> = row
        .get::<Option<Vec<i64>>, _>("indexes")
        .unwrap_or_default();
    let mut keep = vec![false; streets.len()];
    for index in indexes {
        keep[index as usize] = true;
    }
    Ok(streets
        .into_iter()
        .zip(keep)
        .filter_map(|(street, kept)| kept.then_some(street))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overpass_poly_is_lat_lon() {
        assert_eq!(
            overpass_poly(&[(-73.6, 45.48), (-73.59, 45.49)]),
            "45.48 -73.6 45.49 -73.59"
        );
    }

    #[test]
    fn test_build_streets_query_by_polygons_unions_the_rings() {
        let query = build_streets_query_by_polygons(&[
            vec![(-73.6, 45.48), (-73.59, 45.49), (-73.6, 45.48)],
            vec![(-74.0, 46.0), (-74.1, 46.1), (-74.0, 46.0)],
        ]);
        assert!(query.starts_with("[out:json]"));
        assert_eq!(query.matches("way(poly:").count(), 2);
        assert!(query.contains("way(poly:\"46 -74 46.1 -74.1 46 -74\")"));
        assert!(query.contains(STREET_HIGHWAYS));
        assert!(query.ends_with("out geom;"));
    }

    #[test]
    fn test_build_addresses_query_by_polygons_has_both_entrance_tags_per_ring() {
        let query = build_addresses_query_by_polygons(&[
            vec![(-73.6, 45.48), (-73.59, 45.49), (-73.6, 45.48)],
            vec![(-74.0, 46.0), (-74.1, 46.1), (-74.0, 46.0)],
        ]);
        for tag in ["entrance", "routing:entrance"] {
            let filter = format!("[\"{tag}\"][\"addr:housenumber\"][\"addr:street\"];");
            assert_eq!(query.matches(&filter).count(), 2, "{tag}");
        }
        assert!(query.contains("node(poly:\"46 -74 46.1 -74.1 46 -74\")"));
    }
}
