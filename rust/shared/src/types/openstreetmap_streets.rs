//! Rust type definitions for OpenStreetMap streets data
//!
//! This module provides automatic GeoJSON serialization/deserialization for geometry fields.
//! When working with PostGIS, you can now:
//!
//! 1. **Query with GeoJSON output**: Use `ST_AsGeoJSON()` in your SQL queries
//! 2. **Insert with GeoJSON input**: Use `ST_GeomFromGeoJSON()` in your SQL statements
//! 3. **Automatic conversion**: The `geog` field will automatically deserialize from GeoJSON

use crate::types::OsmId;
use geo_types::LineString;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;
use std::collections::HashMap;

/// Custom deserializer for LineString from GeoJSON
fn deserialize_optional_line_string<'de, D>(
    deserializer: D,
) -> Result<Option<LineString<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    use geo_types::Geometry;
    use serde::de::Error as DeError;

    let geom: Option<Geometry<f64>> = geojson::de::deserialize_optional_geometry(deserializer)?;

    match geom {
        Some(Geometry::LineString(line_string)) => Ok(Some(line_string)),
        Some(_) => Err(D::Error::custom(
            "Expected LineString geometry, got other geometry type",
        )),
        None => Ok(None),
    }
}

/// Custom serializer for LineString to GeoJSON
fn serialize_optional_line_string<S>(
    line_string: &Option<LineString<f64>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    use geo_types::Geometry;

    match line_string {
        Some(line_string) => {
            let geometry = Geometry::LineString(line_string.clone());
            geojson::ser::serialize_geometry(&geometry, serializer)
        }
        None => serializer.serialize_none(),
    }
}

/// Represents a name in a specific language
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalizedName {
    pub language: String,
    pub name: String,
}

/// Represents a street record from OpenStreetMap
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenStreetMapStreetRecord {
    pub osm_id: OsmId,
    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,

    // Highway type
    #[serde(rename = "highway")]
    pub highway: Option<String>,

    // Standard name
    #[serde(rename = "name")]
    pub name: Option<String>,

    // Internationalized names
    #[serde(rename = "name:left")]
    pub name_left: Option<String>,
    #[serde(rename = "name:right")]
    pub name_right: Option<String>,
    #[serde(rename = "int_name")]
    pub int_name: Option<String>,
    #[serde(rename = "loc_name")]
    pub loc_name: Option<String>,
    #[serde(rename = "nat_name")]
    pub nat_name: Option<String>,
    #[serde(rename = "official_name")]
    pub official_name: Option<String>,
    #[serde(rename = "old_name")]
    pub old_name: Option<String>,
    #[serde(rename = "ref_name")]
    pub ref_name: Option<String>,
    #[serde(rename = "reg_name")]
    pub reg_name: Option<String>,
    #[serde(rename = "short_name")]
    pub short_name: Option<String>,
    #[serde(rename = "sorting_name")]
    pub sorting_name: Option<String>,
    #[serde(rename = "alt_name")]
    pub alt_name: Option<String>,
    #[serde(rename = "nickname")]
    pub nickname: Option<String>,
    #[serde(rename = "proposed:name")]
    pub proposed_name: Option<String>,

    // Map of internationalized names by language code
    #[serde(skip)]
    pub localized_names: HashMap<String, HashMap<String, String>>,
}

/// Database representation of an OpenStreetMap street record
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapStreetRecord {
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,

    // Municipality code
    pub municipality_code: Option<String>,

    // Highway type
    #[serde(rename = "highway")]
    pub highway: Option<String>,

    // Standard name
    #[serde(rename = "name")]
    pub name: Option<String>,

    // Internationalized names
    #[serde(rename = "name:left")]
    pub name_left: Option<String>,
    #[serde(rename = "name:right")]
    pub name_right: Option<String>,
    #[serde(rename = "int_name")]
    pub int_name: Option<String>,
    #[serde(rename = "loc_name")]
    pub loc_name: Option<String>,
    #[serde(rename = "nat_name")]
    pub nat_name: Option<String>,
    #[serde(rename = "official_name")]
    pub official_name: Option<String>,
    #[serde(rename = "old_name")]
    pub old_name: Option<String>,
    #[serde(rename = "ref_name")]
    pub ref_name: Option<String>,
    #[serde(rename = "reg_name")]
    pub reg_name: Option<String>,
    #[serde(rename = "short_name")]
    pub short_name: Option<String>,
    #[serde(rename = "sorting_name")]
    pub sorting_name: Option<String>,
    #[serde(rename = "alt_name")]
    pub alt_name: Option<String>,
    #[serde(rename = "nickname")]
    pub nickname: Option<String>,
    #[serde(rename = "proposed:name")]
    pub proposed_name: Option<String>,

    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,
}

/// Street data from OpenStreetMap with database ID and localized tags
/// This type includes the database primary key, all street record fields, and associated localized tags
/// The localized_tags is organized as: language_code -> (tag_type -> tag_value)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmStreetWithIdAndTags {
    pub id: i32,

    // Street record fields (flattened)
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,
    pub municipality_code: Option<String>,

    // Highway type
    pub highway: Option<String>,

    // Standard name fields
    pub name: Option<String>,
    pub name_left: Option<String>,
    pub name_right: Option<String>,
    pub int_name: Option<String>,
    pub loc_name: Option<String>,
    pub nat_name: Option<String>,
    pub official_name: Option<String>,
    pub old_name: Option<String>,
    pub ref_name: Option<String>,
    pub reg_name: Option<String>,
    pub short_name: Option<String>,
    pub sorting_name: Option<String>,
    pub alt_name: Option<String>,
    pub nickname: Option<String>,
    pub proposed_name: Option<String>,

    // Geography field
    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,

    /// Localized tags organized by language code, then by tag type
    /// Example: {"fr": {"name": "Rue Sainte-Catherine", "alt_name": "Ste-Catherine"}, "en": {"name": "Saint Catherine Street"}}
    pub localized_tags: HashMap<String, HashMap<String, String>>,
}

/// OpenStreetMap street with database ID
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmStreetWithId {
    pub id: i32,
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,
    pub municipality_code: Option<String>,
    pub highway: Option<String>,
    pub name: Option<String>,
    pub name_left: Option<String>,
    pub name_right: Option<String>,
    pub int_name: Option<String>,
    pub loc_name: Option<String>,
    pub nat_name: Option<String>,
    pub official_name: Option<String>,
    pub old_name: Option<String>,
    pub ref_name: Option<String>,
    pub reg_name: Option<String>,
    pub short_name: Option<String>,
    pub sorting_name: Option<String>,
    pub alt_name: Option<String>,
    pub nickname: Option<String>,
    pub proposed_name: Option<String>,
    #[serde(
        deserialize_with = "deserialize_optional_line_string",
        serialize_with = "serialize_optional_line_string",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<LineString<f64>>,
}

/// OpenStreetMap localized tag
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmLocalizedTag {
    pub id: i32,
    pub street_id: i32,
    pub language: String,
    pub tag: String,
    pub value: String,
}

/// Parse a WKT LineString string into a LineString
pub fn parse_wkt_linestring(wkt: &str) -> Option<LineString<f64>> {
    if wkt.starts_with("LINESTRING(") && wkt.ends_with(")") {
        let coords_str = &wkt[11..wkt.len() - 1];
        let point_strs: Vec<&str> = coords_str.split(',').collect();

        let mut coords = Vec::new();
        for point_str in point_strs {
            let point_parts: Vec<&str> = point_str.trim().split_whitespace().collect();
            if point_parts.len() == 2 {
                if let (Ok(x), Ok(y)) =
                    (point_parts[0].parse::<f64>(), point_parts[1].parse::<f64>())
                {
                    coords.push(geo_types::Coord { x, y });
                } else {
                    return None; // Failed to parse coordinates
                }
            } else {
                return None; // Invalid coordinate format
            }
        }

        if !coords.is_empty() {
            return Some(LineString(coords));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{OsmElementType, OsmId};
    use geo::{coord, line_string};
    use serde_json;

    #[test]
    fn test_parse_wkt_linestring() {
        // Test valid WKT LineString
        let wkt_str = "LINESTRING(-73.5456 45.5088,-73.5432 45.5076)";
        let line_string = parse_wkt_linestring(wkt_str);

        assert!(line_string.is_some());
        let line_string = line_string.unwrap();
        assert_eq!(line_string.0.len(), 2);
        assert_eq!(line_string.0[0].x, -73.5456);
        assert_eq!(line_string.0[0].y, 45.5088);
        assert_eq!(line_string.0[1].x, -73.5432);
        assert_eq!(line_string.0[1].y, 45.5076);

        // Test invalid WKT
        let invalid_wkt = "INVALID(-73.5456 45.5088,-73.5432 45.5076)";
        let invalid_line_string = parse_wkt_linestring(invalid_wkt);
        assert!(invalid_line_string.is_none());
    }

    #[test]
    fn test_openstreetmap_street_record() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
            coord! { x: -73.5401, y: 45.506 },
        ];

        let record = OpenStreetMapStreetRecord {
            osm_id: OsmId::new(OsmElementType::Way, 12345),
            geog: Some(sample_line_string),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            localized_names: HashMap::new(),
        };

        assert_eq!(record.osm_id.to_string(), "way/12345");
        assert_eq!(record.highway, Some("residential".to_string()));
        assert_eq!(record.name, Some("Rue Sainte-Catherine".to_string()));

        if let Some(line_string) = &record.geog {
            assert_eq!(line_string.0.len(), 3);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_db_openstreetmap_street_record() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
        ];

        let db_record = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some("66023".to_string()),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            geog: Some(sample_line_string),
        };

        assert_eq!(db_record.osm_id, "way/12345");
        assert_eq!(db_record.element_type, "way");
        assert_eq!(db_record.element_id, 12345);
        assert_eq!(db_record.municipality_code, Some("66023".to_string()));
        assert_eq!(db_record.highway, Some("residential".to_string()));
        assert_eq!(db_record.name, Some("Rue Sainte-Catherine".to_string()));

        if let Some(line_string) = &db_record.geog {
            assert_eq!(line_string.0.len(), 2);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_geojson_deserialization() {
        // Test that we can deserialize GeoJSON directly into our record
        let json_with_geojson = r#"{
            "osm_id": "way/12345",
            "element_type": "way",
            "element_id": 12345,
            "highway": "residential",
            "name": "Rue Sainte-Catherine",
            "geog": {
                "type": "LineString",
                "coordinates": [
                    [-73.5456, 45.5088],
                    [-73.5432, 45.5076]
                ]
            }
        }"#;

        let record: DbOpenStreetMapStreetRecord = serde_json::from_str(json_with_geojson).unwrap();

        assert_eq!(record.osm_id, "way/12345");
        assert_eq!(record.name, Some("Rue Sainte-Catherine".to_string()));

        if let Some(line_string) = &record.geog {
            assert_eq!(line_string.0.len(), 2);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
        } else {
            panic!("Expected a LineString geometry from GeoJSON");
        }
    }

    #[test]
    fn test_null_geometry_deserialization() {
        // Test that null geometry deserializes correctly
        let json_with_null_geog = r#"{
            "osm_id": "way/12345",
            "element_type": "way",
            "element_id": 12345,
            "highway": "residential",
            "name": "Rue Sainte-Catherine",
            "geog": null
        }"#;

        let record: DbOpenStreetMapStreetRecord =
            serde_json::from_str(json_with_null_geog).unwrap();
        assert!(record.geog.is_none());
    }

    #[test]
    fn test_osm_street_with_id() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
        ];

        let street = OsmStreetWithId {
            id: 1,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some("66023".to_string()),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            geog: Some(sample_line_string),
        };

        assert_eq!(street.id, 1);
        assert_eq!(street.osm_id, "way/12345");
        assert_eq!(street.name, Some("Rue Sainte-Catherine".to_string()));
    }

    #[test]
    fn test_osm_street_with_id_serialization() {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 },
        ];

        let street = OsmStreetWithId {
            id: 1,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some("66023".to_string()),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            geog: Some(sample_line_string),
        };

        let json = serde_json::to_string(&street).unwrap();
        assert!(json.contains("way/12345"));
        assert!(json.contains("Rue Sainte-Catherine"));

        // Deserialize back
        let deserialized: OsmStreetWithId = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, 1);
        assert_eq!(deserialized.osm_id, "way/12345");
        assert_eq!(deserialized.name, Some("Rue Sainte-Catherine".to_string()));

        if let Some(line_string) = &deserialized.geog {
            assert_eq!(line_string.0.len(), 2);
            assert_eq!(line_string.0[0].x, -73.5456);
            assert_eq!(line_string.0[0].y, 45.5088);
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_osm_localized_tag() {
        let tag = OsmLocalizedTag {
            id: 1,
            street_id: 1,
            language: "fr".to_string(),
            tag: "name".to_string(),
            value: "Rue Sainte-Catherine".to_string(),
        };

        assert_eq!(tag.id, 1);
        assert_eq!(tag.street_id, 1);
        assert_eq!(tag.language, "fr");
        assert_eq!(tag.tag, "name");
        assert_eq!(tag.value, "Rue Sainte-Catherine");
    }

    #[test]
    fn test_osm_localized_tag_serialization() {
        let tag = OsmLocalizedTag {
            id: 1,
            street_id: 1,
            language: "fr".to_string(),
            tag: "name".to_string(),
            value: "Rue Sainte-Catherine".to_string(),
        };

        let json = serde_json::to_string(&tag).unwrap();
        assert!(json.contains("fr"));
        assert!(json.contains("name"));
        assert!(json.contains("Rue Sainte-Catherine"));

        // Deserialize back
        let deserialized: OsmLocalizedTag = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, 1);
        assert_eq!(deserialized.street_id, 1);
        assert_eq!(deserialized.language, "fr");
        assert_eq!(deserialized.tag, "name");
        assert_eq!(deserialized.value, "Rue Sainte-Catherine");
    }

    #[test]
    fn test_multiple_osm_localized_tags() {
        let mut tags = HashMap::new();
        let mut fr_tags = HashMap::new();
        fr_tags.insert("name".to_string(), "Rue Sainte-Catherine".to_string());
        fr_tags.insert("alt_name".to_string(), "Ste-Catherine".to_string());

        let mut en_tags = HashMap::new();
        en_tags.insert("name".to_string(), "Saint Catherine Street".to_string());

        tags.insert("fr".to_string(), fr_tags);
        tags.insert("en".to_string(), en_tags);

        let street_with_tags = OsmStreetWithIdAndTags {
            id: 1,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some("66023".to_string()),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            geog: None,
            localized_tags: tags,
        };

        assert_eq!(street_with_tags.id, 1);
        assert_eq!(street_with_tags.osm_id, "way/12345");
        assert_eq!(
            street_with_tags
                .localized_tags
                .get("fr")
                .unwrap()
                .get("name")
                .unwrap(),
            "Rue Sainte-Catherine"
        );
        assert_eq!(
            street_with_tags
                .localized_tags
                .get("en")
                .unwrap()
                .get("name")
                .unwrap(),
            "Saint Catherine Street"
        );
    }
}

/// Database wrapper for OsmStreetWithId with localized tags array from single query
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct OsmStreetWithIdAndTagsDb {
    pub id: i32,
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,
    pub municipality_code: Option<String>,
    pub highway: Option<String>,
    pub name: Option<String>,
    pub name_left: Option<String>,
    pub name_right: Option<String>,
    pub int_name: Option<String>,
    pub loc_name: Option<String>,
    pub nat_name: Option<String>,
    pub official_name: Option<String>,
    pub old_name: Option<String>,
    pub ref_name: Option<String>,
    pub reg_name: Option<String>,
    pub short_name: Option<String>,
    pub sorting_name: Option<String>,
    pub alt_name: Option<String>,
    pub nickname: Option<String>,
    pub proposed_name: Option<String>,
    pub geog: Option<String>,
    // Array-aggregated localized tags as JSON
    pub localized_tags_json: Option<String>,
}

/// Database representation for OsmStreetWithId
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
#[cfg(feature = "database")]
#[derive(FromRow)]
pub struct OsmStreetWithIdDb {
    pub id: i32,
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,
    pub municipality_code: Option<String>,
    pub highway: Option<String>,
    pub name: Option<String>,
    pub name_left: Option<String>,
    pub name_right: Option<String>,
    pub int_name: Option<String>,
    pub loc_name: Option<String>,
    pub nat_name: Option<String>,
    pub official_name: Option<String>,
    pub old_name: Option<String>,
    pub ref_name: Option<String>,
    pub reg_name: Option<String>,
    pub short_name: Option<String>,
    pub sorting_name: Option<String>,
    pub alt_name: Option<String>,
    pub nickname: Option<String>,
    pub proposed_name: Option<String>,
    pub geog: Option<String>,
}

/// Database representation for OsmLocalizedTag
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
#[cfg(feature = "database")]
#[derive(FromRow)]
pub struct OsmLocalizedTagDb {
    pub id: i32,
    pub street_id: i32,
    pub language: String,
    pub tag: String,
    pub value: String,
}

// Conversion functions from database types to shared types

impl From<OsmStreetWithIdAndTagsDb> for OsmStreetWithIdAndTags {
    fn from(db: OsmStreetWithIdAndTagsDb) -> Self {
        let mut localized_tags = HashMap::new();

        // Parse localized tags from JSON if available
        if let Some(json_str) = db.localized_tags_json {
            if let Ok(tags) = serde_json::from_str::<Vec<OsmLocalizedTagDb>>(&json_str) {
                for tag in tags {
                    let language = tag.language;
                    let tag_type = tag.tag;
                    let value = tag.value;

                    let lang_map = localized_tags.entry(language).or_insert_with(HashMap::new);
                    lang_map.insert(tag_type, value);
                }
            }
        }

        // Parse WKT to LineString if available
        let geog = db.geog.as_deref().and_then(parse_wkt_linestring);

        Self {
            id: db.id,
            osm_id: db.osm_id,
            element_type: db.element_type,
            element_id: db.element_id,
            municipality_code: db.municipality_code,
            highway: db.highway,
            name: db.name,
            name_left: db.name_left,
            name_right: db.name_right,
            int_name: db.int_name,
            loc_name: db.loc_name,
            nat_name: db.nat_name,
            official_name: db.official_name,
            old_name: db.old_name,
            ref_name: db.ref_name,
            reg_name: db.reg_name,
            short_name: db.short_name,
            sorting_name: db.sorting_name,
            alt_name: db.alt_name,
            nickname: db.nickname,
            proposed_name: db.proposed_name,
            geog,
            localized_tags,
        }
    }
}

impl From<OsmStreetWithIdDb> for OsmStreetWithId {
    fn from(db: OsmStreetWithIdDb) -> Self {
        // Parse WKT to LineString if available
        let geog = db.geog.as_deref().and_then(parse_wkt_linestring);

        OsmStreetWithId {
            id: db.id,
            osm_id: db.osm_id,
            element_type: db.element_type,
            element_id: db.element_id,
            municipality_code: db.municipality_code,
            highway: db.highway,
            name: db.name,
            name_left: db.name_left,
            name_right: db.name_right,
            int_name: db.int_name,
            loc_name: db.loc_name,
            nat_name: db.nat_name,
            official_name: db.official_name,
            old_name: db.old_name,
            ref_name: db.ref_name,
            reg_name: db.reg_name,
            short_name: db.short_name,
            sorting_name: db.sorting_name,
            alt_name: db.alt_name,
            nickname: db.nickname,
            proposed_name: db.proposed_name,
            geog,
        }
    }
}

impl From<OsmLocalizedTagDb> for OsmLocalizedTag {
    fn from(db: OsmLocalizedTagDb) -> Self {
        OsmLocalizedTag {
            id: db.id,
            street_id: db.street_id,
            language: db.language,
            tag: db.tag,
            value: db.value,
        }
    }
}
