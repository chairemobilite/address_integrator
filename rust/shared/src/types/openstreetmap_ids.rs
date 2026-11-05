//! Rust type definitions for OpenStreetMap ids
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// Represents an OpenStreetMap element type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OsmElementType {
    #[serde(rename = "node")]
    Node,
    #[serde(rename = "way")]
    Way,
    #[serde(rename = "relation")]
    Relation,
}

/// Represents an OpenStreetMap ID with its type
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsmId {
    pub element_type: OsmElementType,
    pub id: i64,
}

impl OsmId {
    pub fn new(element_type: OsmElementType, id: i64) -> Self {
        Self { element_type, id }
    }

    pub fn from_string(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split('/').collect();
        if parts.len() != 2 {
            return None;
        }
        let element_type = OsmElementType::from_str(parts[0]).ok()?;
        let id = parts[1].parse::<i64>().ok()?;
        Some(Self { element_type, id })
    }

    pub fn to_string_abbreviated(&self) -> String {
        let prefix = match self.element_type {
            OsmElementType::Node => "n",
            OsmElementType::Way => "w",
            OsmElementType::Relation => "r",
        };
        format!("{}{}", prefix, self.id)
    }
}

/// `<type>/<id>`, ex: `way/123`
impl std::fmt::Display for OsmId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.element_type, self.id)
    }
}

impl std::fmt::Display for OsmElementType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OsmElementType::Node => write!(f, "node"),
            OsmElementType::Way => write!(f, "way"),
            OsmElementType::Relation => write!(f, "relation"),
        }
    }
}

impl FromStr for OsmElementType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "node" => Ok(OsmElementType::Node),
            "way" => Ok(OsmElementType::Way),
            "relation" => Ok(OsmElementType::Relation),
            _ => Err(format!("Invalid OSM element type: {}", s)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_osm_id() {
        let osm_id = OsmId::new(OsmElementType::Node, 12345);
        assert_eq!(osm_id.to_string(), "node/12345");
        assert_eq!(osm_id.to_string_abbreviated(), "n12345");

        let osm_id = OsmId::new(OsmElementType::Way, 67890);
        assert_eq!(osm_id.to_string(), "way/67890");
        assert_eq!(osm_id.to_string_abbreviated(), "w67890");

        let osm_id = OsmId::new(OsmElementType::Relation, 54321);
        assert_eq!(osm_id.to_string(), "relation/54321");
        assert_eq!(osm_id.to_string_abbreviated(), "r54321");

        let osm_id = OsmId::from_string("node/12345");
        assert!(osm_id.is_some());
        let osm_id = osm_id.as_ref().unwrap();
        assert_eq!(osm_id.to_string(), "node/12345");
        assert_eq!(osm_id.to_string_abbreviated(), "n12345");

        let osm_id = OsmId::from_string("way/67890");
        assert!(osm_id.is_some());
        let osm_id = osm_id.as_ref().unwrap();
        assert_eq!(osm_id.to_string(), "way/67890");
        assert_eq!(osm_id.to_string_abbreviated(), "w67890");

        let osm_id = OsmId::from_string("relation/54321");
        assert!(osm_id.is_some());
        let osm_id = osm_id.as_ref().unwrap();
        assert_eq!(osm_id.to_string(), "relation/54321");
        assert_eq!(osm_id.to_string_abbreviated(), "r54321");

        let osm_id = OsmId::from_string("invalid/id");
        assert!(osm_id.is_none());
    }
}
