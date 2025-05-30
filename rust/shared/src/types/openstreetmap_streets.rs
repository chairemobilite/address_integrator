use crate::types::OsmId;
use geo::Geometry;
use geo_types::LineString;
use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;
use std::collections::HashMap;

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
    pub geog: Option<Geometry<f64>>,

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
    pub localized_names: HashMap<String, String>,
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
}

/// Database record with geography field as LineString
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapStreetRecordGeogAsLineString {
    #[serde(flatten)]
    pub base: DbOpenStreetMapStreetRecord,
    pub geog: Option<Geometry<f64>>,
}

/// Database record with geography field as text
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
pub struct DbOpenStreetMapStreetRecordGeogAsText {
    #[serde(flatten)]
    pub base: DbOpenStreetMapStreetRecord,
    pub geog: Option<String>,
}

impl DbOpenStreetMapStreetRecordGeogAsLineString {
    pub fn new(base: DbOpenStreetMapStreetRecord, geog: Option<LineString<f64>>) -> Self {
        let geometry = geog.map(Geometry::LineString);
        Self {
            base,
            geog: geometry,
        }
    }

    pub fn line_string(&self) -> Option<&LineString<f64>> {
        if let Some(Geometry::LineString(line_string)) = &self.geog {
            Some(line_string)
        } else {
            None
        }
    }
}

impl DbOpenStreetMapStreetRecordGeogAsText {
    pub fn new(base: DbOpenStreetMapStreetRecord, geog: Option<String>) -> Self {
        Self { base, geog }
    }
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
    pub geog: Option<String>,

    /// Localized tags organized by language code, then by tag type
    /// Example: {"fr": {"name": "Rue Sainte-Catherine", "alt_name": "Ste-Catherine"}, "en": {"name": "Saint Catherine Street"}}
    pub localized_tags: HashMap<String, HashMap<String, String>>,
}

/// Street data from OpenStreetMap with database ID
/// This type includes the database primary key along with the street record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmStreetWithId {
    pub id: i32,
    #[serde(flatten)]
    pub street: DbOpenStreetMapStreetRecordGeogAsText,
}

/// Localized tags for OSM streets
/// Represents additional language-specific tags stored separately from the main street record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmLocalizedTag {
    pub id: i32,
    pub street_id: i32,
    pub language: String,
    pub tag: String,
    pub value: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{OsmElementType, OsmId};
    use geo::point;
    use std::collections::HashMap;

    #[test]
    fn test_openstreetmap_street_record() {
        let sample_point = point!(x: -73.5456, y: 45.5088);
        let sample_point_2 = point!(x: -73.5567, y: 45.5188);
        let sample_line_string = LineString::from(vec![sample_point, sample_point_2]);
        let geometry = Geometry::LineString(sample_line_string);

        let mut localized_names = HashMap::new();
        localized_names.insert("fr".to_string(), "Rue Sainte-Catherine".to_string());
        localized_names.insert("en".to_string(), "Saint Catherine Street".to_string());

        let record = OpenStreetMapStreetRecord {
            osm_id: OsmId::new(OsmElementType::Way, 12345),
            geog: Some(geometry),
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: Some("Rue Sainte-Catherine Ouest".to_string()),
            name_right: Some("Rue Sainte-Catherine Est".to_string()),
            int_name: Some("Saint Catherine Street".to_string()),
            loc_name: Some("Ste-Cath".to_string()),
            nat_name: None,
            official_name: Some("Rue Sainte-Catherine".to_string()),
            old_name: Some("Rue Sainte-Catherine Ouest".to_string()),
            ref_name: None,
            reg_name: None,
            short_name: Some("Ste-Cath".to_string()),
            sorting_name: None,
            alt_name: Some("Sainte-Catherine".to_string()),
            nickname: None,
            proposed_name: None,
            localized_names,
        };

        assert_eq!(record.osm_id.to_string(), "way/12345");
        assert_eq!(record.highway, Some("residential".to_string()));
        assert_eq!(record.name, Some("Rue Sainte-Catherine".to_string()));
        assert_eq!(record.localized_names.len(), 2);
        assert_eq!(
            record.localized_names.get("fr"),
            Some(&"Rue Sainte-Catherine".to_string())
        );
        assert_eq!(
            record.localized_names.get("en"),
            Some(&"Saint Catherine Street".to_string())
        );

        if let Some(Geometry::LineString(line_string)) = &record.geog {
            let points: Vec<_> = line_string.points().collect();
            assert_eq!(points.len(), 2);
            assert_eq!(points[0].x(), sample_point.x());
            assert_eq!(points[0].y(), sample_point.y());
            assert_eq!(points[1].x(), sample_point_2.x());
            assert_eq!(points[1].y(), sample_point_2.y());
        } else {
            panic!("Expected a LineString geometry");
        }
    }

    #[test]
    fn test_db_openstreetmap_street_record() {
        let record = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: None,
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: Some("Rue Sainte-Catherine Ouest".to_string()),
            name_right: Some("Rue Sainte-Catherine Est".to_string()),
            int_name: Some("Saint Catherine Street".to_string()),
            loc_name: Some("Ste-Cath".to_string()),
            nat_name: None,
            official_name: Some("Rue Sainte-Catherine".to_string()),
            old_name: Some("Rue Sainte-Catherine Ouest".to_string()),
            ref_name: None,
            reg_name: None,
            short_name: Some("Ste-Cath".to_string()),
            sorting_name: None,
            alt_name: Some("Sainte-Catherine".to_string()),
            nickname: None,
            proposed_name: None,
        };

        assert_eq!(record.osm_id, "way/12345");
        assert_eq!(record.element_type, "way");
        assert_eq!(record.element_id, 12345);
        assert_eq!(record.highway, Some("residential".to_string()));
        assert_eq!(record.name, Some("Rue Sainte-Catherine".to_string()));
    }

    #[test]
    fn test_db_openstreetmap_street_record_geog_as_text() {
        let base = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: None,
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
        };

        let geog_text = Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string());
        let record = DbOpenStreetMapStreetRecordGeogAsText::new(base, geog_text.clone());

        assert_eq!(record.base.osm_id, "way/12345");
        assert_eq!(record.geog, geog_text);
    }

    #[test]
    fn test_osm_street_with_id() {
        let base = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: None,
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: Some("Rue Sainte-Catherine".to_string()),
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
        };

        let street_record = DbOpenStreetMapStreetRecordGeogAsText {
            base,
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
        };

        let street_with_id = OsmStreetWithId {
            id: 1001,
            street: street_record,
        };

        assert_eq!(street_with_id.id, 1001);
        assert_eq!(street_with_id.street.base.osm_id, "way/12345");
        assert_eq!(
            street_with_id.street.base.name,
            Some("Rue Sainte-Catherine".to_string())
        );
        assert_eq!(
            street_with_id.street.base.highway,
            Some("residential".to_string())
        );
        assert!(street_with_id.street.geog.is_some());
    }

    #[test]
    fn test_osm_street_with_id_serialization() {
        let base = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: None,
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
        };

        let street_record = DbOpenStreetMapStreetRecordGeogAsText {
            base,
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
        };

        let street_with_id = OsmStreetWithId {
            id: 1001,
            street: street_record,
        };

        // Test serialization
        let json = serde_json::to_string(&street_with_id).expect("Should serialize");
        assert!(json.contains("\"id\":1001"));
        assert!(json.contains("\"osm_id\":\"way/12345\""));
        assert!(json.contains("\"name\":\"Rue Sainte-Catherine\""));

        // Test deserialization
        let deserialized: OsmStreetWithId =
            serde_json::from_str(&json).expect("Should deserialize");
        assert_eq!(deserialized.id, street_with_id.id);
        assert_eq!(
            deserialized.street.base.osm_id,
            street_with_id.street.base.osm_id
        );
        assert_eq!(
            deserialized.street.base.name,
            street_with_id.street.base.name
        );
    }

    #[test]
    fn test_osm_localized_tag() {
        let tag = OsmLocalizedTag {
            id: 1,
            street_id: 1001,
            language: "fr".to_string(),
            tag: "name".to_string(),
            value: "Rue Sainte-Catherine".to_string(),
        };

        assert_eq!(tag.id, 1);
        assert_eq!(tag.street_id, 1001);
        assert_eq!(tag.language, "fr");
        assert_eq!(tag.tag, "name");
        assert_eq!(tag.value, "Rue Sainte-Catherine");
    }

    #[test]
    fn test_osm_localized_tag_serialization() {
        let tag = OsmLocalizedTag {
            id: 1,
            street_id: 1001,
            language: "fr".to_string(),
            tag: "name".to_string(),
            value: "Rue Sainte-Catherine".to_string(),
        };

        // Test serialization
        let json = serde_json::to_string(&tag).expect("Should serialize");
        assert!(json.contains("\"id\":1"));
        assert!(json.contains("\"street_id\":1001"));
        assert!(json.contains("\"language\":\"fr\""));
        assert!(json.contains("\"tag\":\"name\""));
        assert!(json.contains("\"value\":\"Rue Sainte-Catherine\""));

        // Test deserialization
        let deserialized: OsmLocalizedTag =
            serde_json::from_str(&json).expect("Should deserialize");
        assert_eq!(deserialized.id, tag.id);
        assert_eq!(deserialized.street_id, tag.street_id);
        assert_eq!(deserialized.language, tag.language);
        assert_eq!(deserialized.tag, tag.tag);
        assert_eq!(deserialized.value, tag.value);
    }

    #[test]
    fn test_multiple_osm_localized_tags() {
        let tags = vec![
            OsmLocalizedTag {
                id: 1,
                street_id: 1001,
                language: "fr".to_string(),
                tag: "name".to_string(),
                value: "Rue Sainte-Catherine".to_string(),
            },
            OsmLocalizedTag {
                id: 2,
                street_id: 1001,
                language: "en".to_string(),
                tag: "name".to_string(),
                value: "Saint Catherine Street".to_string(),
            },
            OsmLocalizedTag {
                id: 3,
                street_id: 1001,
                language: "fr".to_string(),
                tag: "alt_name".to_string(),
                value: "Ste-Catherine".to_string(),
            },
        ];

        assert_eq!(tags.len(), 3);

        // Test that all tags belong to the same street
        assert!(tags.iter().all(|tag| tag.street_id == 1001));

        // Test language distribution
        let french_tags: Vec<_> = tags.iter().filter(|tag| tag.language == "fr").collect();
        let english_tags: Vec<_> = tags.iter().filter(|tag| tag.language == "en").collect();
        assert_eq!(french_tags.len(), 2);
        assert_eq!(english_tags.len(), 1);

        // Test tag types
        let name_tags: Vec<_> = tags.iter().filter(|tag| tag.tag == "name").collect();
        let alt_name_tags: Vec<_> = tags.iter().filter(|tag| tag.tag == "alt_name").collect();
        assert_eq!(name_tags.len(), 2);
        assert_eq!(alt_name_tags.len(), 1);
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

/// Database wrapper for OsmStreetWithId with FromRow derive for database queries
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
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

/// Database wrapper for OsmLocalizedTag with FromRow derive for database queries
#[derive(Debug, Clone)]
#[cfg_attr(feature = "database", derive(FromRow))]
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
        // Parse localized tags from JSON and organize them by language and tag type
        let localized_tags = if let Some(json_str) = db.localized_tags_json {
            if let Ok(tags_vec) = serde_json::from_str::<Vec<OsmLocalizedTag>>(&json_str) {
                let mut tags_map: HashMap<String, HashMap<String, String>> = HashMap::new();
                for tag in tags_vec {
                    tags_map
                        .entry(tag.language)
                        .or_insert_with(HashMap::new)
                        .insert(tag.tag, tag.value);
                }
                tags_map
            } else {
                HashMap::new()
            }
        } else {
            HashMap::new()
        };

        OsmStreetWithIdAndTags {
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
            geog: db.geog,
            localized_tags,
        }
    }
}

impl From<OsmStreetWithIdDb> for OsmStreetWithId {
    fn from(db: OsmStreetWithIdDb) -> Self {
        OsmStreetWithId {
            id: db.id,
            street: DbOpenStreetMapStreetRecordGeogAsText {
                base: DbOpenStreetMapStreetRecord {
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
                },
                geog: db.geog,
            },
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
