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

    // Extract coordinates
    let mut coordinates = Vec::new();

    // Check if it's a FeatureCollection
    if let Some(features) = geojson["features"].as_array() {
        for feature in features {
            if let Some(geometry) = feature["geometry"].as_object() {
                if geometry["type"].as_str() == Some("Polygon") {
                    if let Some(coords) = geometry["coordinates"].as_array() {
                        if let Some(outer_ring) = coords.first().and_then(|c| c.as_array()) {
                            // Extract coordinates from outer ring
                            for point in outer_ring {
                                if let (Some(lon), Some(lat)) =
                                    (point[0].as_f64(), point[1].as_f64())
                                {
                                    coordinates.push((lon, lat));
                                }
                            }
                            // If we found a polygon, break
                            if !coordinates.is_empty() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    // Check if it's a Feature with a Polygon
    else if geojson["type"].as_str() == Some("Feature") {
        if let Some(geometry) = geojson["geometry"].as_object() {
            if geometry["type"].as_str() == Some("Polygon") {
                if let Some(coords) = geometry["coordinates"].as_array() {
                    if let Some(outer_ring) = coords.first().and_then(|c| c.as_array()) {
                        // Extract coordinates from outer ring
                        for point in outer_ring {
                            if let (Some(lon), Some(lat)) = (point[0].as_f64(), point[1].as_f64()) {
                                coordinates.push((lon, lat));
                            }
                        }
                    }
                }
            }
        }
    }
    // Check if it's a direct Polygon
    else if geojson["type"].as_str() == Some("Polygon") {
        if let Some(coords) = geojson["coordinates"].as_array() {
            if let Some(outer_ring) = coords.first().and_then(|c| c.as_array()) {
                // Extract coordinates from outer ring
                for point in outer_ring {
                    if let (Some(lon), Some(lat)) = (point[0].as_f64(), point[1].as_f64()) {
                        coordinates.push((lon, lat));
                    }
                }
            }
        }
    }

    if coordinates.is_empty() {
        return Err(anyhow::anyhow!("No polygon found in the GeoJSON file"));
    }

    Ok(coordinates)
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
}
