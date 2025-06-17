use crate::types::adresses_quebec_routes::DbAdressesQuebecRouteRecord;
use crate::types::dgeq::OdonymDbRecord;
use crate::types::openstreetmap_streets::{OsmLocalizedTag, OsmStreetWithId};
use crate::types::property_registry::PropertyRegistryRecord;
use crate::types::quebec_odonyms::{DbDesofficializedOdonymRecord, DbOfficialOdonymRecord};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Database record for combined streets table
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedStreetRecord {
    pub id: i32,
    pub uuid: String,
    pub municipality_code: Option<i32>,
    pub full_name: Option<String>,
    pub homogenized_name: Option<String>,
    pub specific: Option<String>,
    pub generic: Option<String>,
    pub link: Option<String>,
    pub number: Option<i32>,
    pub direction: Option<String>,
    pub generic_before: Option<bool>,
    pub postal_full_name: Option<String>,
    pub sign_name: Option<String>,
    pub old_municipality_name: Option<String>,
    pub dgeq_odonym_no_sequence: Option<i32>,
    pub quebec_odonym_id: Option<i32>,
    pub aq_routes_idrte: Option<String>,
    pub alt_names: Option<Vec<String>>,
    pub note: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Combined data for a street from multiple sources
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombinedStreetData {
    /// OpenStreetMap streets with database IDs
    pub osm_streets: Vec<OsmStreetWithId>,
    /// Localized tags for OSM streets, grouped by street ID
    pub osm_localized_tags: HashMap<i32, Vec<OsmLocalizedTag>>,
    /// Official odonyms from Quebec government
    pub quebec_official_odonyms: Vec<DbOfficialOdonymRecord>,
    /// Desofficialized (former) odonyms from Quebec government
    pub quebec_desofficialized_odonyms: Vec<DbDesofficializedOdonymRecord>,
    /// Routes from Adresses Quebec database
    pub adresses_quebec_routes: Vec<DbAdressesQuebecRouteRecord>,
    /// DGEQ odonyms
    pub dgeq_odonyms: Vec<OdonymDbRecord>,
    /// Property registry addresses from Quebec government having this street
    pub property_registry_addresses: Vec<PropertyRegistryRecord>,
    /// Alternative names for this street
    pub alt_names: Vec<String>,
}

impl CombinedStreetData {
    /// Create a new empty combined street data
    pub fn new() -> Self {
        Self {
            osm_streets: Vec::new(),
            osm_localized_tags: HashMap::new(),
            quebec_official_odonyms: Vec::new(),
            quebec_desofficialized_odonyms: Vec::new(),
            adresses_quebec_routes: Vec::new(),
            dgeq_odonyms: Vec::new(),
            property_registry_addresses: Vec::new(),
            alt_names: Vec::new(),
        }
    }

    /// Check if the combined street data is empty
    pub fn is_empty(&self) -> bool {
        self.osm_streets.is_empty()
            && self.quebec_official_odonyms.is_empty()
            && self.quebec_desofficialized_odonyms.is_empty()
            && self.adresses_quebec_routes.is_empty()
            && self.dgeq_odonyms.is_empty()
            && self.alt_names.is_empty()
    }
}

impl Default for CombinedStreetData {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{coord, line_string};

    use serde_json;

    fn create_sample_osm_street(id: i32, osm_id: &str, name: &str) -> OsmStreetWithId {
        OsmStreetWithId {
            id,
            osm_id: osm_id.to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            municipality_code: Some("66023".to_string()),
            highway: Some("residential".to_string()),
            name: Some(name.to_string()),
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
        }
    }

    fn create_sample_osm_localized_tag(
        id: i32,
        street_id: i32,
        language: &str,
        tag: &str,
        value: &str,
    ) -> OsmLocalizedTag {
        OsmLocalizedTag {
            id,
            street_id,
            language: language.to_string(),
            tag: tag.to_string(),
            value: value.to_string(),
        }
    }

    fn create_sample_official_odonym() -> DbOfficialOdonymRecord {
        DbOfficialOdonymRecord {
            id: 1,
            name: "Rue Sainte-Catherine".to_string(),
            mtq_number: Some("MTQ-12345".to_string()),
            entity_type: "Voie de communication".to_string(),
            geographic_code: 12345,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: "2022-01-15".to_string(),
            publication_date: "2022-02-01".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Sainte-Catherine".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: None,
            created_at: None,
            updated_at: None,
        }
    }

    fn create_sample_desofficialized_odonym() -> DbDesofficializedOdonymRecord {
        DbDesofficializedOdonymRecord {
            id: Some(1),
            original_id: 12346,
            former_official_name: "Rue Saint-Jacques".to_string(),
            official_name_id: Some(1),
            official_name: Some("Rue Saint-Jacques Ouest".to_string()),
            entity_type: "Voie de communication".to_string(),
            geographic_code: 12345,
            municipality: "Montréal".to_string(),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: "2020-01-15".to_string(),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Saint-Jacques".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: None,
            created_at: None,
            updated_at: None,
        }
    }

    fn create_sample_adresses_quebec_route() -> DbAdressesQuebecRouteRecord {
        let sample_line_string = line_string![
            coord! { x: -73.5456, y: 45.5088 },
            coord! { x: -73.5432, y: 45.5076 }
        ];

        DbAdressesQuebecRouteRecord {
            ogc_fid: 1,
            idrte: "RTQ2500000123".to_string(),
            version: Some("2023-01".to_string()),
            norte: Some(132),
            clsrte: Some("Autoroute".to_string()),
            clsfnction: Some("National".to_string()),
            caractrte: Some("Pavée".to_string()),
            gamunnom: Some("Montréal".to_string()),
            drmunnom: Some("Montréal".to_string()),
            gaarrnom: None,
            drarrnom: None,
            gaodogener: Some("Rue".to_string()),
            gaodoparti: None,
            gaodospeci: Some("Sainte-Catherine".to_string()),
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: None,
            drodospeci: Some("Sainte-Catherine".to_string()),
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: Some("O".to_string()),
            gaparite: Some("I".to_string()),
            drparite: Some("P".to_string()),
            gaminadr: Some(101),
            gaminsuf: None,
            gamaxadr: Some(199),
            gamaxsuf: None,
            drminadr: Some(100),
            drminsuf: None,
            drmaxadr: Some(200),
            drmaxsuf: None,
            gestion: Some("Municipal".to_string()),
            producteur: Some("AQ".to_string()),
            idproduct: Some("AQ2023-01".to_string()),
            qualif: Some("1".to_string()),
            geog: Some(sample_line_string),
        }
    }

    #[test]
    fn test_combined_street_data_new() {
        let combined = CombinedStreetData::new();

        assert!(combined.osm_streets.is_empty());
        assert!(combined.osm_localized_tags.is_empty());
        assert!(combined.quebec_official_odonyms.is_empty());
        assert!(combined.quebec_desofficialized_odonyms.is_empty());
        assert!(combined.adresses_quebec_routes.is_empty());
        assert!(combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_default() {
        let combined = CombinedStreetData::default();

        assert!(combined.osm_streets.is_empty());
        assert!(combined.osm_localized_tags.is_empty());
        assert!(combined.quebec_official_odonyms.is_empty());
        assert!(combined.quebec_desofficialized_odonyms.is_empty());
        assert!(combined.adresses_quebec_routes.is_empty());
        assert!(combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_with_osm_data() {
        let mut combined = CombinedStreetData::new();

        // Add OSM street
        let osm_street = create_sample_osm_street(1, "way/12345", "Rue Sainte-Catherine");
        combined.osm_streets.push(osm_street);

        // Add localized tags
        let mut localized_tags = Vec::new();
        localized_tags.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        localized_tags.push(create_sample_osm_localized_tag(
            2,
            1,
            "en",
            "name",
            "Saint Catherine Street",
        ));
        combined.osm_localized_tags.insert(1, localized_tags);

        assert_eq!(combined.osm_streets.len(), 1);
        assert_eq!(combined.osm_localized_tags.len(), 1);
        assert_eq!(combined.osm_localized_tags.get(&1).unwrap().len(), 2);
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_with_quebec_odonyms() {
        let mut combined = CombinedStreetData::new();

        // Add official odonym
        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());

        // Add desofficialized odonym
        combined
            .quebec_desofficialized_odonyms
            .push(create_sample_desofficialized_odonym());

        assert_eq!(combined.quebec_official_odonyms.len(), 1);
        assert_eq!(combined.quebec_desofficialized_odonyms.len(), 1);
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_with_adresses_quebec() {
        let mut combined = CombinedStreetData::new();

        // Add Adresses Quebec route
        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());

        assert_eq!(combined.adresses_quebec_routes.len(), 1);
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_with_all_sources() {
        let mut combined = CombinedStreetData::new();

        // Add data from all sources
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        combined.osm_streets.push(create_sample_osm_street(
            2,
            "way/67890",
            "Boulevard René-Lévesque",
        ));

        let mut localized_tags_1 = Vec::new();
        localized_tags_1.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        localized_tags_1.push(create_sample_osm_localized_tag(
            2,
            1,
            "en",
            "name",
            "Saint Catherine Street",
        ));
        combined.osm_localized_tags.insert(1, localized_tags_1);

        let mut localized_tags_2 = Vec::new();
        localized_tags_2.push(create_sample_osm_localized_tag(
            3,
            2,
            "fr",
            "name",
            "Boulevard René-Lévesque",
        ));
        combined.osm_localized_tags.insert(2, localized_tags_2);

        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());
        combined
            .quebec_desofficialized_odonyms
            .push(create_sample_desofficialized_odonym());
        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());

        assert_eq!(combined.osm_streets.len(), 2);
        assert_eq!(combined.osm_localized_tags.len(), 2);
        assert_eq!(combined.quebec_official_odonyms.len(), 1);
        assert_eq!(combined.quebec_desofficialized_odonyms.len(), 1);
        assert_eq!(combined.adresses_quebec_routes.len(), 1);
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_serialization() {
        let mut combined = CombinedStreetData::new();

        // Add one street from each source
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));

        let mut localized_tags = Vec::new();
        localized_tags.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        combined.osm_localized_tags.insert(1, localized_tags);

        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());
        combined
            .quebec_desofficialized_odonyms
            .push(create_sample_desofficialized_odonym());
        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());

        // Test serialization
        let json = serde_json::to_string(&combined).unwrap();

        // Test deserialization
        let deserialized: CombinedStreetData = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.osm_streets.len(), 1);
        assert_eq!(deserialized.osm_localized_tags.len(), 1);
        assert_eq!(deserialized.quebec_official_odonyms.len(), 1);
        assert_eq!(deserialized.quebec_desofficialized_odonyms.len(), 1);
        assert_eq!(deserialized.adresses_quebec_routes.len(), 1);
    }

    #[test]
    fn test_combined_street_data_is_empty_edge_cases() {
        // Test with only OSM streets
        let mut combined = CombinedStreetData::new();
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        assert!(!combined.is_empty());

        // Test with only Quebec official odonyms
        let mut combined = CombinedStreetData::new();
        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());
        assert!(!combined.is_empty());

        // Test with only Quebec desofficialized odonyms
        let mut combined = CombinedStreetData::new();
        combined
            .quebec_desofficialized_odonyms
            .push(create_sample_desofficialized_odonym());
        assert!(!combined.is_empty());

        // Test with only Adresses Quebec routes
        let mut combined = CombinedStreetData::new();
        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_localized_tags_grouping() {
        let mut combined = CombinedStreetData::new();

        // Add two streets
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        combined.osm_streets.push(create_sample_osm_street(
            2,
            "way/67890",
            "Boulevard René-Lévesque",
        ));

        // Add localized tags for first street
        let mut localized_tags_1 = Vec::new();
        localized_tags_1.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        localized_tags_1.push(create_sample_osm_localized_tag(
            2,
            1,
            "en",
            "name",
            "Saint Catherine Street",
        ));
        combined.osm_localized_tags.insert(1, localized_tags_1);

        // Add localized tags for second street
        let mut localized_tags_2 = Vec::new();
        localized_tags_2.push(create_sample_osm_localized_tag(
            3,
            2,
            "fr",
            "name",
            "Boulevard René-Lévesque",
        ));
        localized_tags_2.push(create_sample_osm_localized_tag(
            4,
            2,
            "en",
            "name",
            "René-Lévesque Boulevard",
        ));
        combined.osm_localized_tags.insert(2, localized_tags_2);

        // Check that tags are properly grouped by street ID
        assert_eq!(combined.osm_localized_tags.len(), 2);
        assert_eq!(combined.osm_localized_tags.get(&1).unwrap().len(), 2);
        assert_eq!(combined.osm_localized_tags.get(&2).unwrap().len(), 2);

        // Check specific tags
        let street_1_tags = combined.osm_localized_tags.get(&1).unwrap();
        let street_2_tags = combined.osm_localized_tags.get(&2).unwrap();

        assert_eq!(street_1_tags[0].value, "Rue Sainte-Catherine");
        assert_eq!(street_1_tags[1].value, "Saint Catherine Street");
        assert_eq!(street_2_tags[0].value, "Boulevard René-Lévesque");
        assert_eq!(street_2_tags[1].value, "René-Lévesque Boulevard");
    }

    #[test]
    fn test_combined_street_data_with_alt_names() {
        let mut combined = CombinedStreetData::new();

        // Add alternative names
        combined.alt_names.push("Rue Ste-Catherine".to_string());
        combined.alt_names.push("St Catherine Street".to_string());
        combined.alt_names.push("Catherine Street".to_string());

        assert_eq!(combined.alt_names.len(), 3);
        assert!(!combined.is_empty());

        // Check specific alt names
        assert_eq!(combined.alt_names[0], "Rue Ste-Catherine");
        assert_eq!(combined.alt_names[1], "St Catherine Street");
        assert_eq!(combined.alt_names[2], "Catherine Street");
    }

    #[test]
    fn test_combined_street_data_with_alt_names_and_other_sources() {
        let mut combined = CombinedStreetData::new();

        // Add one street from each source
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());
        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());

        // Add alt names
        combined.alt_names.push("Rue Ste-Catherine".to_string());
        combined.alt_names.push("St Catherine Street".to_string());

        // Should not be empty with data from multiple sources
        assert!(!combined.is_empty());
        assert_eq!(combined.osm_streets.len(), 1);
        assert_eq!(combined.quebec_official_odonyms.len(), 1);
        assert_eq!(combined.adresses_quebec_routes.len(), 1);
        assert_eq!(combined.alt_names.len(), 2);
    }

    #[test]
    fn test_combined_street_data_empty_with_alt_names() {
        let mut combined = CombinedStreetData::new();

        // Empty combined data should be empty even with alt_names initialized
        assert!(combined.alt_names.is_empty());
        assert!(combined.is_empty());

        // Add alt names - should no longer be empty
        combined.alt_names.push("Alternative Name".to_string());
        assert!(!combined.is_empty());
        assert_eq!(combined.alt_names.len(), 1);
    }

    #[test]
    fn test_combined_street_record_creation() {
        let record = CombinedStreetRecord {
            id: 1,
            uuid: "550e8400-e29b-41d4-a716-446655440000".to_string(),
            municipality_code: Some(66023),
            full_name: Some("Rue Sainte-Catherine Ouest".to_string()),
            homogenized_name: Some("SAINTE-CATHERINE OUEST RUE".to_string()),
            specific: Some("Sainte-Catherine".to_string()),
            generic: Some("Rue".to_string()),
            link: Some("Ouest".to_string()),
            number: None,
            direction: Some("Ouest".to_string()),
            generic_before: Some(true),
            postal_full_name: Some("Rue Sainte-Catherine O".to_string()),
            sign_name: Some("Ste-Catherine O".to_string()),
            old_municipality_name: None,
            dgeq_odonym_no_sequence: Some(12345),
            quebec_odonym_id: Some(1),
            aq_routes_idrte: Some("RTQ2500000123".to_string()),
            alt_names: Some(vec![
                "Rue Ste-Catherine Ouest".to_string(),
                "St Catherine Street West".to_string(),
            ]),
            note: Some("Main commercial street".to_string()),
            created_at: Some("2025-01-01T00:00:00Z".to_string()),
            updated_at: None,
        };

        assert_eq!(record.id, 1);
        assert_eq!(record.municipality_code, Some(66023));
        assert_eq!(
            record.full_name,
            Some("Rue Sainte-Catherine Ouest".to_string())
        );
        assert_eq!(record.alt_names.as_ref().unwrap().len(), 2);
        assert_eq!(
            record.alt_names.as_ref().unwrap()[0],
            "Rue Ste-Catherine Ouest"
        );
    }

    #[test]
    fn test_combined_street_record_serialization() {
        let record = CombinedStreetRecord {
            id: 1,
            uuid: "550e8400-e29b-41d4-a716-446655440000".to_string(),
            municipality_code: Some(66023),
            full_name: Some("Rue Sainte-Catherine".to_string()),
            homogenized_name: Some("SAINTE-CATHERINE RUE".to_string()),
            specific: Some("Sainte-Catherine".to_string()),
            generic: Some("Rue".to_string()),
            link: None,
            number: None,
            direction: None,
            generic_before: Some(true),
            postal_full_name: None,
            sign_name: None,
            old_municipality_name: None,
            dgeq_odonym_no_sequence: None,
            quebec_odonym_id: None,
            aq_routes_idrte: None,
            alt_names: Some(vec![
                "Rue Ste-Catherine".to_string(),
                "St Catherine Street".to_string(),
            ]),
            note: None,
            created_at: None,
            updated_at: None,
        };

        // Test serialization
        let json = serde_json::to_string(&record).unwrap();

        // Test deserialization
        let deserialized: CombinedStreetRecord = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, 1);
        assert_eq!(deserialized.alt_names.as_ref().unwrap().len(), 2);
        assert_eq!(
            deserialized.alt_names.as_ref().unwrap()[0],
            "Rue Ste-Catherine"
        );
        assert_eq!(
            deserialized.alt_names.as_ref().unwrap()[1],
            "St Catherine Street"
        );
    }
}
