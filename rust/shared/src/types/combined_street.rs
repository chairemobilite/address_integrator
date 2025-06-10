use crate::types::{
    DbAdressesQuebecRouteRecordGeogAsText, DbDesofficializedOdonymRecord, DbOfficialOdonymRecord,
    OdonymDbRecord, OsmLocalizedTag, OsmStreetWithId, PropertyRegistryRecord,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Combined street data from all sources
/// This type aggregates street information from OpenStreetMap, Quebec Odonyms, and Adresses Quebec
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
    pub adresses_quebec_routes: Vec<DbAdressesQuebecRouteRecordGeogAsText>,
    /// DGEQ odonyms
    pub dgeq_odonyms: Vec<OdonymDbRecord>,
    /// Property registry addresses from Quebec government having this street
    pub property_registry_addresses: Vec<PropertyRegistryRecord>,
}

impl CombinedStreetData {
    /// Create a new empty CombinedStreetData instance
    pub fn new() -> Self {
        Self {
            osm_streets: Vec::new(),
            osm_localized_tags: HashMap::new(),
            quebec_official_odonyms: Vec::new(),
            quebec_desofficialized_odonyms: Vec::new(),
            adresses_quebec_routes: Vec::new(),
            dgeq_odonyms: Vec::new(),
            property_registry_addresses: Vec::new(),
        }
    }

    /// Get the total number of streets across all sources
    pub fn total_count(&self) -> usize {
        self.osm_streets.len()
            + self.quebec_official_odonyms.len()
            + self.quebec_desofficialized_odonyms.len()
            + self.adresses_quebec_routes.len()
            + self.dgeq_odonyms.len()
            + self.property_registry_addresses.len()
    }

    /// Check if the combined data is empty
    pub fn is_empty(&self) -> bool {
        self.osm_streets.is_empty()
            && self.quebec_official_odonyms.is_empty()
            && self.quebec_desofficialized_odonyms.is_empty()
            && self.adresses_quebec_routes.is_empty()
            && self.dgeq_odonyms.is_empty()
            && self.property_registry_addresses.is_empty()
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
    use crate::types::{
        DbAdressesQuebecRouteRecord, DbOpenStreetMapStreetRecord,
        DbOpenStreetMapStreetRecordGeogAsText,
    };

    fn create_sample_osm_street(id: i32, osm_id: &str, name: &str) -> OsmStreetWithId {
        let base = DbOpenStreetMapStreetRecord {
            osm_id: osm_id.to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            highway: Some("residential".to_string()),
            municipality_code: Some("12345".to_string()),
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
        };

        let street_record = DbOpenStreetMapStreetRecordGeogAsText {
            base,
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
        };

        OsmStreetWithId {
            id,
            street: street_record,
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

    fn create_sample_adresses_quebec_route() -> DbAdressesQuebecRouteRecordGeogAsText {
        let base = DbAdressesQuebecRouteRecord {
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
        };

        DbAdressesQuebecRouteRecordGeogAsText {
            base,
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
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
        assert_eq!(combined.total_count(), 0);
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
        assert_eq!(combined.total_count(), 0);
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
        assert_eq!(combined.total_count(), 1);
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
        assert_eq!(combined.total_count(), 2);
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
        assert_eq!(combined.total_count(), 1);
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
        assert_eq!(combined.total_count(), 5); // 2 OSM + 1 official + 1 desofficialized + 1 AQ route
        assert!(!combined.is_empty());
    }

    #[test]
    fn test_combined_street_data_serialization() {
        let mut combined = CombinedStreetData::new();

        // Add some sample data
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());

        // Test serialization
        let json = serde_json::to_string(&combined).expect("Should serialize");
        assert!(json.contains("\"osm_streets\""));
        assert!(json.contains("\"quebec_official_odonyms\""));
        assert!(json.contains("\"way/12345\""));
        assert!(json.contains("\"Rue Sainte-Catherine\""));

        // Test deserialization
        let deserialized: CombinedStreetData =
            serde_json::from_str(&json).expect("Should deserialize");
        assert_eq!(deserialized.osm_streets.len(), combined.osm_streets.len());
        assert_eq!(
            deserialized.quebec_official_odonyms.len(),
            combined.quebec_official_odonyms.len()
        );
        assert_eq!(deserialized.total_count(), combined.total_count());
    }

    #[test]
    fn test_combined_street_data_total_count_edge_cases() {
        let mut combined = CombinedStreetData::new();

        // Test with only one source
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        assert_eq!(combined.total_count(), 1);

        // Add more from different sources
        combined
            .quebec_official_odonyms
            .push(create_sample_official_odonym());
        assert_eq!(combined.total_count(), 2);

        combined
            .quebec_desofficialized_odonyms
            .push(create_sample_desofficialized_odonym());
        assert_eq!(combined.total_count(), 3);

        combined
            .adresses_quebec_routes
            .push(create_sample_adresses_quebec_route());
        assert_eq!(combined.total_count(), 4);
    }

    #[test]
    fn test_combined_street_data_is_empty_edge_cases() {
        let mut combined = CombinedStreetData::new();
        assert!(combined.is_empty());

        // Add and remove data to test empty state
        combined.osm_streets.push(create_sample_osm_street(
            1,
            "way/12345",
            "Rue Sainte-Catherine",
        ));
        assert!(!combined.is_empty());

        combined.osm_streets.clear();
        assert!(combined.is_empty());

        // Test with localized tags only (should still be empty since they don't count towards total)
        let mut localized_tags = Vec::new();
        localized_tags.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        combined.osm_localized_tags.insert(1, localized_tags);
        assert!(combined.is_empty()); // Localized tags don't count towards emptiness
    }

    #[test]
    fn test_combined_street_data_localized_tags_grouping() {
        let mut combined = CombinedStreetData::new();

        // Add multiple streets with localized tags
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
        let mut tags_street_1 = Vec::new();
        tags_street_1.push(create_sample_osm_localized_tag(
            1,
            1,
            "fr",
            "name",
            "Rue Sainte-Catherine",
        ));
        tags_street_1.push(create_sample_osm_localized_tag(
            2,
            1,
            "en",
            "name",
            "Saint Catherine Street",
        ));
        tags_street_1.push(create_sample_osm_localized_tag(
            3,
            1,
            "fr",
            "alt_name",
            "Ste-Catherine",
        ));
        combined.osm_localized_tags.insert(1, tags_street_1);

        // Add localized tags for second street
        let mut tags_street_2 = Vec::new();
        tags_street_2.push(create_sample_osm_localized_tag(
            4,
            2,
            "fr",
            "name",
            "Boulevard René-Lévesque",
        ));
        tags_street_2.push(create_sample_osm_localized_tag(
            5,
            2,
            "en",
            "name",
            "René Lévesque Boulevard",
        ));
        combined.osm_localized_tags.insert(2, tags_street_2);

        // Test grouping
        assert_eq!(combined.osm_localized_tags.len(), 2);
        assert_eq!(combined.osm_localized_tags.get(&1).unwrap().len(), 3);
        assert_eq!(combined.osm_localized_tags.get(&2).unwrap().len(), 2);

        // Test that tags are properly associated with their streets
        let street_1_tags = combined.osm_localized_tags.get(&1).unwrap();
        assert!(street_1_tags.iter().all(|tag| tag.street_id == 1));

        let street_2_tags = combined.osm_localized_tags.get(&2).unwrap();
        assert!(street_2_tags.iter().all(|tag| tag.street_id == 2));
    }
}
