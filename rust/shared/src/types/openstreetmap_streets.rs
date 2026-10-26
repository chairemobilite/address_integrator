//! Rust type definitions for OpenStreetMap streets data
//!
//! Street records intentionally have no geometry field: OpenStreetMap remains the source of
//! truth and can be re-fetched live via Overpass whenever spatial data is needed. Nothing in the
//! street name validation pipeline consumes street geometry, so it is not persisted (see
//! AUDIT_TODO.md section 1.1 for the rationale). OSM *addresses*, on the other hand, keep their
//! `geog: Option<Point>` field in `openstreetmap_addresses.rs`.

use crate::types::OsmId;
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
    pub municipality_code: Option<i32>,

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
    #[serde(rename = "full_name")]
    pub full_name: Option<String>,
    #[serde(rename = "bridge:name")]
    pub bridge_name: Option<String>,
    #[serde(rename = "tunnel:name")]
    pub tunnel_name: Option<String>,
    /// Route number, e.g. `344` for `Route 344`
    #[serde(rename = "ref")]
    pub r#ref: Option<String>,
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
    pub municipality_code: Option<i32>,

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
    pub municipality_code: Option<i32>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{OsmElementType, OsmId};
    use serde_json;

    #[test]
    fn test_openstreetmap_street_record() {
        let record = OpenStreetMapStreetRecord {
            osm_id: OsmId::new(OsmElementType::Way, 12345),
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
    }

    #[test]
    fn test_db_openstreetmap_street_record() {
        let db_record = DbOpenStreetMapStreetRecord {
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some(66023),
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
            full_name: None,
            bridge_name: None,
            tunnel_name: None,
            r#ref: None,
        };

        assert_eq!(db_record.osm_id, "way/12345");
        assert_eq!(db_record.element_type, "way");
        assert_eq!(db_record.element_id, 12345);
        assert_eq!(db_record.municipality_code, Some(66023));
        assert_eq!(db_record.highway, Some("residential".to_string()));
        assert_eq!(db_record.name, Some("Rue Sainte-Catherine".to_string()));
    }

    #[test]
    fn test_json_deserialization() {
        // Records coming from the Overpass client no longer carry any geometry field
        let json = r#"{
            "osm_id": "way/12345",
            "element_type": "way",
            "element_id": 12345,
            "highway": "residential",
            "name": "Rue Sainte-Catherine"
        }"#;

        let record: DbOpenStreetMapStreetRecord = serde_json::from_str(json).unwrap();

        assert_eq!(record.osm_id, "way/12345");
        assert_eq!(record.name, Some("Rue Sainte-Catherine".to_string()));
    }

    #[test]
    fn test_osm_street_with_id() {
        let street = OsmStreetWithId {
            id: 1,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some(66023),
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

        assert_eq!(street.id, 1);
        assert_eq!(street.osm_id, "way/12345");
        assert_eq!(street.name, Some("Rue Sainte-Catherine".to_string()));
    }

    #[test]
    fn test_osm_street_with_id_serialization() {
        let street = OsmStreetWithId {
            id: 1,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some(66023),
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

        let json = serde_json::to_string(&street).unwrap();
        assert!(json.contains("way/12345"));
        assert!(json.contains("Rue Sainte-Catherine"));

        // Deserialize back
        let deserialized: OsmStreetWithId = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, 1);
        assert_eq!(deserialized.osm_id, "way/12345");
        assert_eq!(deserialized.name, Some("Rue Sainte-Catherine".to_string()));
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
            municipality_code: Some(66023),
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
    pub municipality_code: Option<i32>,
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
    // Array-aggregated localized tags as JSON
    pub localized_tags_json: Option<String>,
}

/// Database representation for OsmStreetWithId
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct OsmStreetWithIdDb {
    pub id: i32,
    pub osm_id: String,
    pub element_type: String,
    pub element_id: i64,
    pub municipality_code: Option<i32>,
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
}

/// Database representation for OsmLocalizedTag
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde_as]
#[skip_serializing_none]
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
            localized_tags,
        }
    }
}

impl From<OsmStreetWithIdDb> for OsmStreetWithId {
    fn from(db: OsmStreetWithIdDb) -> Self {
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
