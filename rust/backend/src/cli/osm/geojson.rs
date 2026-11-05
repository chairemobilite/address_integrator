//! Polygon of a GeoJSON file, to import the OSM data inside it

use anyhow::{Context, Result};
use serde_json::{self, Value};
use std::fs::File;
use std::io::Read;

/// Read a GeoJSON file and extract the first polygon
pub(crate) fn read_geojson_polygon(file_path: &str) -> Result<Vec<(f64, f64)>> {
    // Open and read the file
    let mut file =
        File::open(file_path).context(format!("Failed to open GeoJSON file: {}", file_path))?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)
        .context("Failed to read GeoJSON file")?;

    // Parse the GeoJSON
    let geojson: Value = serde_json::from_str(&contents).context("Failed to parse GeoJSON")?;

    let coordinates = first_polygon(&geojson);

    if coordinates.is_empty() {
        return Err(anyhow::anyhow!("No polygon found in the GeoJSON file"));
    }

    Ok(coordinates)
}

/// `(lon, lat)` points of the first polygon (outer ring) of a GeoJSON FeatureCollection, Feature
/// or Polygon, empty when there is none
fn first_polygon(geojson: &Value) -> Vec<(f64, f64)> {
    if let Some(features) = geojson["features"].as_array() {
        features
            .iter()
            .map(|feature| polygon_outer_ring(&feature["geometry"]))
            .find(|ring| !ring.is_empty())
            .unwrap_or_default()
    } else if geojson["type"].as_str() == Some("Feature") {
        polygon_outer_ring(&geojson["geometry"])
    } else {
        polygon_outer_ring(geojson)
    }
}

/// `(lon, lat)` points of the outer ring of a GeoJSON Polygon geometry, empty for other geometries
fn polygon_outer_ring(geometry: &Value) -> Vec<(f64, f64)> {
    if geometry["type"].as_str() != Some("Polygon") {
        return Vec::new();
    }
    geometry["coordinates"][0]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|point| Some((point[0].as_f64()?, point[1].as_f64()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geojson_polygon_feature() {
        // Create a temporary GeoJSON file
        let temp_dir = std::env::temp_dir();
        let file_path = temp_dir.join("test_polygon.geojson");
        let geojson = r#"{
            "type": "Feature",
            "properties": {},
            "geometry": {
                "type": "Polygon",
                "coordinates": [
                    [
                        [-73.6, 45.5],
                        [-73.6, 45.6],
                        [-73.5, 45.6],
                        [-73.5, 45.5],
                        [-73.6, 45.5]
                    ]
                ]
            }
        }"#;

        std::fs::write(&file_path, geojson).expect("Failed to write test GeoJSON file");

        // Test reading the polygon
        let coordinates = read_geojson_polygon(file_path.to_str().unwrap()).unwrap();

        assert_eq!(coordinates.len(), 5);
        assert_eq!(coordinates[0], (-73.6, 45.5));
        assert_eq!(coordinates[1], (-73.6, 45.6));
        assert_eq!(coordinates[2], (-73.5, 45.6));
        assert_eq!(coordinates[3], (-73.5, 45.5));
        assert_eq!(coordinates[4], (-73.6, 45.5));

        // Clean up
        std::fs::remove_file(file_path).ok();
    }

    #[test]
    fn test_first_polygon() {
        let ring = vec![(-73.6, 45.5), (-73.6, 45.6), (-73.5, 45.6), (-73.6, 45.5)];
        let coordinates =
            serde_json::json!([[[-73.6, 45.5], [-73.6, 45.6], [-73.5, 45.6], [-73.6, 45.5]]]);
        let polygon = serde_json::json!({"type": "Polygon", "coordinates": coordinates});
        let point = serde_json::json!({"type": "Point", "coordinates": [-73.6, 45.5]});
        let cases = [
            ("polygon", polygon.clone(), ring.clone()),
            (
                "feature",
                serde_json::json!({"type": "Feature", "geometry": polygon}),
                ring.clone(),
            ),
            (
                "first polygon feature of a collection",
                serde_json::json!({"type": "FeatureCollection", "features": [
                    {"type": "Feature", "geometry": point},
                    {"type": "Feature", "geometry": polygon},
                ]}),
                ring.clone(),
            ),
            (
                "collection without polygon",
                serde_json::json!({"type": "FeatureCollection", "features": [{"type": "Feature", "geometry": point}]}),
                vec![],
            ),
            ("point", point.clone(), vec![]),
            (
                "feature without geometry",
                serde_json::json!({"type": "Feature"}),
                vec![],
            ),
        ];
        for (label, geojson, expected) in cases {
            assert_eq!(first_polygon(&geojson), expected, "{label}");
        }
    }
}
