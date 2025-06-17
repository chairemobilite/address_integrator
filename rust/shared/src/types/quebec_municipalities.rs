//! Rust type definitions for Quebec Municipalities, MRCs, and Boroughs data

use geo_types::MultiPolygon;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_with::{serde_as, skip_serializing_none};
#[cfg(feature = "database")]
use sqlx::FromRow;

/// CSV record format for Quebec municipalities
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MunicipalityCsvRecord {
    #[serde(rename = "mcode")]
    pub code: String,
    #[serde(rename = "munnom")]
    pub name: String,
    #[serde(rename = "madr1")]
    pub physical_address_line1: Option<String>,
    #[serde(rename = "madr2")]
    pub physical_address_line2: Option<String>,
    #[serde(rename = "madr3")]
    pub postal_address_line1: Option<String>,
    #[serde(rename = "madr4")]
    pub postal_address_line2: Option<String>,
    #[serde(rename = "mcodpos")]
    pub postal_code: Option<String>,
    #[serde(rename = "mcourriel")]
    pub email: Option<String>,
    #[serde(rename = "mweb")]
    pub website: Option<String>,
    #[serde(rename = "mtel")]
    pub phone: Option<String>,
    #[serde(rename = "mfax")]
    pub fax: Option<String>,
    #[serde(rename = "mcodedesi")]
    pub designation_code: Option<String>,
    #[serde(rename = "mdes")]
    pub designation: Option<String>,
    #[serde(rename = "mgentile")]
    pub demonym: Option<String>,
    #[serde(rename = "regadm")]
    pub administrative_region: Option<String>,
    #[serde(rename = "divrec")]
    pub census_division: Option<String>,
    #[serde(rename = "mrc")]
    pub mrc: Option<String>,
    #[serde(rename = "admregionale")]
    pub regional_administration: Option<String>,
    #[serde(rename = "horsmrcautoch")]
    pub outside_aboriginal_mrc: Option<String>,
    #[serde(rename = "mdatcons")]
    pub constitution_date: Option<String>,
    #[serde(rename = "mdatregi")]
    pub regime_change_date: Option<String>,
    #[serde(rename = "msuperf")]
    pub area_km2: Option<f64>,
    #[serde(rename = "mpopul")]
    pub decreed_population: Option<i32>,
    #[serde(rename = "datelec")]
    pub next_election_date: Option<String>,
    #[serde(rename = "electype")]
    pub election_type: Option<String>,
    #[serde(rename = "delectype")]
    pub election_type_description: Option<String>,
    #[serde(rename = "elecmode")]
    pub election_mode: Option<String>,
    #[serde(rename = "delecmode")]
    pub election_mode_description: Option<String>,
    #[serde(rename = "divter")]
    pub territorial_division: Option<String>,
    #[serde(rename = "mcm")]
    pub metropolitan_community: Option<String>,
    #[serde(rename = "mcirc")]
    pub constituencies: Option<String>,
    #[serde(rename = "msupft")]
    pub terrestrial_area: Option<f64>,
    #[serde(rename = "maire")]
    pub mayor: Option<String>,
    #[serde(rename = "con1")]
    pub councillor_01: Option<String>,
    #[serde(rename = "con2")]
    pub councillor_02: Option<String>,
    #[serde(rename = "con3")]
    pub councillor_03: Option<String>,
    #[serde(rename = "con4")]
    pub councillor_04: Option<String>,
    #[serde(rename = "con5")]
    pub councillor_05: Option<String>,
    #[serde(rename = "con6")]
    pub councillor_06: Option<String>,
    #[serde(rename = "con7")]
    pub councillor_07: Option<String>,
    #[serde(rename = "con8")]
    pub councillor_08: Option<String>,
    #[serde(rename = "con9")]
    pub councillor_09: Option<String>,
    #[serde(rename = "con10")]
    pub councillor_10: Option<String>,
    #[serde(rename = "con11")]
    pub councillor_11: Option<String>,
    #[serde(rename = "con12")]
    pub councillor_12: Option<String>,
    #[serde(rename = "con13")]
    pub councillor_13: Option<String>,
    #[serde(rename = "con14")]
    pub councillor_14: Option<String>,
    #[serde(rename = "con15")]
    pub councillor_15: Option<String>,
    #[serde(rename = "con16")]
    pub councillor_16: Option<String>,
    #[serde(rename = "con17")]
    pub councillor_17: Option<String>,
    #[serde(rename = "con18")]
    pub councillor_18: Option<String>,
    #[serde(rename = "con19")]
    pub councillor_19: Option<String>,
    #[serde(rename = "con20")]
    pub councillor_20: Option<String>,
    #[serde(rename = "dirgen")]
    pub director_general: Option<String>,
    #[serde(rename = "dirsecpub")]
    pub public_security_director: Option<String>,
    #[serde(rename = "tres")]
    pub treasurer: Option<String>,
    #[serde(rename = "gref")]
    pub clerk: Option<String>,
    #[serde(rename = "sectres")]
    pub secretary_treasurer: Option<String>,
    #[serde(rename = "polic")]
    pub police_director: Option<String>,
    #[serde(rename = "incen")]
    pub fire_director: Option<String>,
    #[serde(rename = "loisir")]
    pub recreation_director: Option<String>,
    #[serde(rename = "trvpub")]
    pub public_works_director: Option<String>,
    #[serde(rename = "mesurg")]
    pub emergency_coordinator: Option<String>,
    #[serde(rename = "urban")]
    pub urban_planning_manager: Option<String>,
    #[serde(rename = "communic")]
    pub communications_director: Option<String>,
    #[serde(rename = "permis")]
    pub permits_manager: Option<String>,
    #[serde(rename = "batim")]
    pub building_inspector: Option<String>,
    #[serde(rename = "nd")]
    pub not_used: Option<String>,
}

/// Database representation of a Quebec municipality
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbMunicipalityRecord {
    pub id: Option<i32>,
    pub code: String,
    pub code_int: Option<i32>,
    pub name: String,
    pub physical_address_line1: Option<String>,
    pub physical_address_line2: Option<String>,
    pub postal_address_line1: Option<String>,
    pub postal_address_line2: Option<String>,
    pub postal_code: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub phone: Option<String>,
    pub fax: Option<String>,
    pub designation_code: Option<String>,
    pub designation: Option<String>,
    pub demonym: Option<String>,
    pub administrative_region: Option<String>,
    pub census_division: Option<String>,
    pub mrc: Option<String>,
    pub mrc_id: Option<i32>,
    pub regional_administration: Option<String>,
    pub outside_aboriginal_mrc: Option<String>,
    pub constitution_date: Option<String>,
    pub regime_change_date: Option<String>,
    pub area_km2: Option<f64>,
    pub decreed_population: Option<i32>,
    pub next_election_date: Option<String>,
    pub election_type: Option<String>,
    pub election_type_description: Option<String>,
    pub election_mode: Option<String>,
    pub election_mode_description: Option<String>,
    pub territorial_division: Option<String>,
    pub metropolitan_community: Option<String>,
    pub constituencies: Option<String>,
    pub terrestrial_area: Option<f64>,
    pub mayor: Option<String>,
    pub councillors: Option<Vec<String>>, // Array of councillor names
    pub director_general: Option<String>,
    pub public_security_director: Option<String>,
    pub treasurer: Option<String>,
    pub clerk: Option<String>,
    pub secretary_treasurer: Option<String>,
    pub police_director: Option<String>,
    pub fire_director: Option<String>,
    pub recreation_director: Option<String>,
    pub public_works_director: Option<String>,
    pub emergency_coordinator: Option<String>,
    pub urban_planning_manager: Option<String>,
    pub communications_director: Option<String>,
    pub permits_manager: Option<String>,
    pub building_inspector: Option<String>,
    // Geographic data - automatically deserialized from GeoJSON
    #[serde(
        deserialize_with = "deserialize_optional_multipolygon",
        serialize_with = "serialize_optional_multipolygon",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<MultiPolygon<f64>>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// CSV record format for Quebec MRCs
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MrcCsvRecord {
    #[serde(rename = "mrccod")]
    pub code: String,
    #[serde(rename = "mrcnom")]
    pub name: String,
    #[serde(rename = "mrcadr1")]
    pub physical_address_line1: Option<String>,
    #[serde(rename = "mrcadr2")]
    pub physical_address_line2: Option<String>,
    #[serde(rename = "mrcadr3")]
    pub postal_address_line1: Option<String>,
    #[serde(rename = "mrcadr4")]
    pub postal_address_line2: Option<String>,
    #[serde(rename = "mrccodp")]
    pub postal_code: Option<String>,
    #[serde(rename = "mrctel")]
    pub phone: Option<String>,
    #[serde(rename = "mrcfax")]
    pub fax: Option<String>,
    #[serde(rename = "mrccourriel")]
    pub email: Option<String>,
    #[serde(rename = "mrcweb")]
    pub website: Option<String>,
    #[serde(rename = "mrcdateconsti")]
    pub constitution_date: Option<String>,
    #[serde(rename = "mrcpopul")]
    pub population: Option<i32>,
    #[serde(rename = "mrcregion")]
    pub region: Option<String>,
    #[serde(rename = "mrccodedesi")]
    pub designation_code: Option<String>,
    #[serde(rename = "mrcdescdesi")]
    pub designation_description: Option<String>,
    #[serde(rename = "msupf")]
    pub total_area: Option<f64>,
    #[serde(rename = "msupft")]
    pub terrestrial_area: Option<f64>,
    #[serde(rename = "president")]
    pub president: Option<String>,
    #[serde(rename = "prefet")]
    pub prefect: Option<String>,
    #[serde(rename = "tres")]
    pub treasurer: Option<String>,
    #[serde(rename = "sectres")]
    pub secretary_treasurer: Option<String>,
    #[serde(rename = "amenage")]
    pub planning_manager: Option<String>,
    #[serde(rename = "urbanisme")]
    pub urban_planning_manager: Option<String>,
}

/// Database representation of a Quebec MRC
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbMrcRecord {
    pub id: Option<i32>,
    pub code: String,
    pub name: String,
    pub physical_address_line1: Option<String>,
    pub physical_address_line2: Option<String>,
    pub postal_address_line1: Option<String>,
    pub postal_address_line2: Option<String>,
    pub postal_code: Option<String>,
    pub phone: Option<String>,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
    pub constitution_date: Option<String>,
    pub population: Option<i32>,
    pub region: Option<String>,
    pub designation_code: Option<String>,
    pub designation_description: Option<String>,
    pub total_area: Option<f64>,
    pub terrestrial_area: Option<f64>,
    pub president: Option<String>,
    pub prefect: Option<String>,
    pub treasurer: Option<String>,
    pub secretary_treasurer: Option<String>,
    pub planning_manager: Option<String>,
    pub urban_planning_manager: Option<String>,
    // Geographic data - automatically serialized/deserialized from GeoJSON
    #[serde(
        deserialize_with = "deserialize_optional_multipolygon",
        serialize_with = "serialize_optional_multipolygon",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<MultiPolygon<f64>>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// CSV record format for Quebec boroughs (boroughs)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoroughCsvRecord {
    #[serde(rename = "arrcod")]
    pub code: String,
    #[serde(rename = "arrnom")]
    pub name: String,
    #[serde(rename = "arrville")]
    pub municipality_name: Option<String>,
    #[serde(rename = "arrcode")]
    pub municipality_code: Option<String>,
    #[serde(rename = "arradr1")]
    pub physical_address_line1: Option<String>,
    #[serde(rename = "arradr2")]
    pub physical_address_line2: Option<String>,
    #[serde(rename = "arradr3")]
    pub postal_address_line1: Option<String>,
    #[serde(rename = "arradr4")]
    pub postal_address_line2: Option<String>,
    #[serde(rename = "arrcodp")]
    pub postal_code: Option<String>,
    #[serde(rename = "arrtel")]
    pub phone: Option<String>,
    #[serde(rename = "arrfax")]
    pub fax: Option<String>,
    #[serde(rename = "arrcourriel")]
    pub email: Option<String>,
    #[serde(rename = "arrregion")]
    pub region: Option<String>,
    #[serde(rename = "arrmrc")]
    pub mrc: Option<String>,
    #[serde(rename = "arrhorsmrcautoch")]
    pub outside_aboriginal_mrc: Option<String>,
    #[serde(rename = "arrcm")]
    pub metropolitan_community: Option<String>,
    #[serde(rename = "arrgentile")]
    pub demonym: Option<String>,
    #[serde(rename = "arradrinternet")]
    pub website: Option<String>,
    #[serde(rename = "arrdateconsti")]
    pub constitution_date: Option<String>,
    #[serde(rename = "arrdateproelec")]
    pub election_date: Option<String>,
    #[serde(rename = "president")]
    pub president: Option<String>,
    #[serde(rename = "directeur")]
    pub director: Option<String>,
    #[serde(rename = "con01")]
    pub councillor_01: Option<String>,
    #[serde(rename = "con02")]
    pub councillor_02: Option<String>,
    #[serde(rename = "con03")]
    pub councillor_03: Option<String>,
    #[serde(rename = "con04")]
    pub councillor_04: Option<String>,
    #[serde(rename = "con05")]
    pub councillor_05: Option<String>,
    #[serde(rename = "con06")]
    pub councillor_06: Option<String>,
    #[serde(rename = "con07")]
    pub councillor_07: Option<String>,
    #[serde(rename = "con08")]
    pub councillor_08: Option<String>,
    #[serde(rename = "con09")]
    pub councillor_09: Option<String>,
    #[serde(rename = "con10")]
    pub councillor_10: Option<String>,
    #[serde(rename = "con11")]
    pub councillor_11: Option<String>,
    #[serde(rename = "con12")]
    pub councillor_12: Option<String>,
    #[serde(rename = "con13")]
    pub councillor_13: Option<String>,
    #[serde(rename = "con14")]
    pub councillor_14: Option<String>,
    #[serde(rename = "con15")]
    pub councillor_15: Option<String>,
    #[serde(rename = "con16")]
    pub councillor_16: Option<String>,
    #[serde(rename = "con17")]
    pub councillor_17: Option<String>,
    #[serde(rename = "con18")]
    pub councillor_18: Option<String>,
    #[serde(rename = "con19")]
    pub councillor_19: Option<String>,
    #[serde(rename = "con20")]
    pub councillor_20: Option<String>,
}

/// Database representation of a Quebec borough (borough)
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "database", derive(FromRow))]
pub struct DbBoroughRecord {
    pub id: Option<i32>,
    pub code: String,
    pub name: String,
    pub municipality_name: Option<String>,
    pub municipality_code: Option<String>,
    pub municipality_id: Option<i32>,
    pub physical_address_line1: Option<String>,
    pub physical_address_line2: Option<String>,
    pub postal_address_line1: Option<String>,
    pub postal_address_line2: Option<String>,
    pub postal_code: Option<String>,
    pub phone: Option<String>,
    pub fax: Option<String>,
    pub email: Option<String>,
    pub region: Option<String>,
    pub mrc: Option<String>,
    pub outside_aboriginal_mrc: Option<String>,
    pub metropolitan_community: Option<String>,
    pub demonym: Option<String>,
    pub website: Option<String>,
    pub constitution_date: Option<String>,
    pub election_date: Option<String>,
    pub president: Option<String>,
    pub director: Option<String>,
    pub councillors: Option<Vec<String>>, // Array of councillor names
    // Geographic data - automatically serialized/deserialized from GeoJSON
    #[serde(
        deserialize_with = "deserialize_optional_multipolygon",
        serialize_with = "serialize_optional_multipolygon",
        skip_serializing_if = "Option::is_none",
        default
    )]
    pub geog: Option<MultiPolygon<f64>>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Custom deserializer for MultiPolygon from GeoJSON
fn deserialize_optional_multipolygon<'de, D>(
    deserializer: D,
) -> Result<Option<MultiPolygon<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    use geo_types::Geometry;
    use serde::de::Error as DeError;

    let geom: Option<Geometry<f64>> = geojson::de::deserialize_optional_geometry(deserializer)?;

    match geom {
        Some(Geometry::MultiPolygon(multipolygon)) => Ok(Some(multipolygon)),
        Some(_) => Err(D::Error::custom(
            "Expected MultiPolygon geometry, got other geometry type",
        )),
        None => Ok(None),
    }
}

/// Custom serializer for MultiPolygon to GeoJSON
fn serialize_optional_multipolygon<S>(
    multipolygon: &Option<MultiPolygon<f64>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match multipolygon {
        Some(mp) => {
            let geom = geo_types::Geometry::MultiPolygon(mp.clone());
            geojson::ser::serialize_geometry(&geom, serializer)
        }
        None => serializer.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_types::Polygon;

    // Helper function to create a test MultiPolygon
    fn create_test_multipolygon() -> MultiPolygon<f64> {
        let exterior = vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
            (0.0, 0.0),
        ];
        let interior = vec![(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0), (2.0, 2.0)];

        let polygon = Polygon::new(
            exterior
                .into_iter()
                .map(|(x, y)| (x.into(), y.into()))
                .collect(),
            vec![interior
                .into_iter()
                .map(|(x, y)| (x.into(), y.into()))
                .collect()],
        );

        MultiPolygon(vec![polygon])
    }

    #[test]
    fn test_municipality_csv_record() {
        let record = MunicipalityCsvRecord {
            code: "12345".to_string(),
            name: "Ville-Test-Example".to_string(),
            physical_address_line1: Some("123, rue Test-Example".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("123, rue Test-Example".to_string()),
            postal_address_line2: None,
            postal_code: Some("T0T0T0".to_string()),
            email: Some("info@test-municipality.example".to_string()),
            website: Some("www.test-municipality.example".to_string()),
            phone: Some("555-TEST-001".to_string()),
            fax: Some("555-TEST-002".to_string()),
            designation_code: Some("V".to_string()),
            designation: Some("Ville".to_string()),
            demonym: Some("Test-Citoyens".to_string()),
            administrative_region: Some("Region-Test-Example (06)".to_string()),
            census_division: Some("Division-Test-Demo (66)".to_string()),
            mrc: Some("MRC-Test-Fictional (661)".to_string()),
            regional_administration: None,
            outside_aboriginal_mrc: None,
            constitution_date: Some("2002-01-01".to_string()),
            regime_change_date: None,
            area_km2: Some(365.13),
            decreed_population: Some(1762949),
            next_election_date: Some("2025-11-02".to_string()),
            election_type: Some("GEN".to_string()),
            election_type_description: Some("Élection générale".to_string()),
            election_mode: Some("SCRU".to_string()),
            election_mode_description: Some("Scrutin".to_string()),
            territorial_division: Some("Agglomération-Test".to_string()),
            metropolitan_community: Some("Community-Test-Example".to_string()),
            constituencies: Some("District-Test-1, District-Test-2".to_string()),
            terrestrial_area: Some(365.13),
            mayor: Some("Patricia Test-Mayor".to_string()),
            councillor_01: Some("C1".to_string()),
            councillor_02: Some("C2".to_string()),
            councillor_03: Some("C3".to_string()),
            councillor_04: Some("C4".to_string()),
            councillor_05: Some("C5".to_string()),
            councillor_06: Some("C6".to_string()),
            councillor_07: Some("C7".to_string()),
            councillor_08: Some("C8".to_string()),
            councillor_09: Some("C9".to_string()),
            councillor_10: Some("C10".to_string()),
            councillor_11: Some("C11".to_string()),
            councillor_12: Some("C12".to_string()),
            councillor_13: Some("C13".to_string()),
            councillor_14: Some("C14".to_string()),
            councillor_15: Some("C15".to_string()),
            councillor_16: Some("C16".to_string()),
            councillor_17: Some("C17".to_string()),
            councillor_18: Some("C18".to_string()),
            councillor_19: Some("C19".to_string()),
            councillor_20: Some("C20".to_string()),
            director_general: Some("D1".to_string()),
            public_security_director: Some("D2".to_string()),
            treasurer: Some("D3".to_string()),
            clerk: Some("D4".to_string()),
            secretary_treasurer: None,
            police_director: Some("D5".to_string()),
            fire_director: Some("D6".to_string()),
            recreation_director: Some("D7".to_string()),
            public_works_director: Some("D8".to_string()),
            emergency_coordinator: Some("D9".to_string()),
            urban_planning_manager: Some("D10".to_string()),
            communications_director: Some("D11".to_string()),
            permits_manager: Some("D12".to_string()),
            building_inspector: Some("D13".to_string()),
            not_used: None,
        };

        assert_eq!(record.code, "12345");
        assert_eq!(record.name, "Ville-Test-Example");
        assert_eq!(record.postal_code, Some("T0T0T0".to_string()));
    }

    #[test]
    fn test_mrc_csv_record() {
        let record = MrcCsvRecord {
            code: "01".to_string(),
            name: "MRC-Test-Example".to_string(),
            physical_address_line1: Some("456, avenue Test-Demo".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("456, avenue Test-Demo".to_string()),
            postal_address_line2: None,
            postal_code: Some("T1T1T1".to_string()),
            phone: Some("555-TEST-MRC".to_string()),
            fax: Some("555-TEST-FAX".to_string()),
            email: Some("info@test-mrc.example".to_string()),
            website: Some("www.test-mrc.example".to_string()),
            constitution_date: Some("1982-01-01".to_string()),
            population: Some(200000),
            region: Some("Region-Test-Demo (01)".to_string()),
            designation_code: Some("MRC".to_string()),
            designation_description: Some("Municipalité régionale de comté".to_string()),
            total_area: Some(22185.46),
            terrestrial_area: Some(22185.46),
            president: Some("Pierre Exemple".to_string()),
            prefect: Some("Pierre Exemple".to_string()),
            treasurer: Some("Marie Test".to_string()),
            secretary_treasurer: Some("Marie Test".to_string()),
            planning_manager: Some("Jean Demo".to_string()),
            urban_planning_manager: Some("Jean Demo".to_string()),
        };

        assert_eq!(record.code, "01");
        assert_eq!(record.name, "MRC-Test-Example");
        assert_eq!(record.postal_code, Some("T1T1T1".to_string()));
        assert_eq!(record.phone, Some("555-TEST-MRC".to_string()));
        assert_eq!(record.fax, Some("555-TEST-FAX".to_string()));
        assert_eq!(record.email, Some("info@test-mrc.example".to_string()));
        assert_eq!(record.website, Some("www.test-mrc.example".to_string()));
        assert_eq!(record.constitution_date, Some("1982-01-01".to_string()));
        assert_eq!(record.population, Some(200000));
        assert_eq!(record.region, Some("Region-Test-Demo (01)".to_string()));
        assert_eq!(record.designation_code, Some("MRC".to_string()));
        assert_eq!(
            record.designation_description,
            Some("Municipalité régionale de comté".to_string())
        );
        assert_eq!(record.total_area, Some(22185.46));
        assert_eq!(record.terrestrial_area, Some(22185.46));
        assert_eq!(record.president, Some("Pierre Exemple".to_string()));
        assert_eq!(record.prefect, Some("Pierre Exemple".to_string()));
        assert_eq!(record.treasurer, Some("Marie Test".to_string()));
        assert_eq!(record.secretary_treasurer, Some("Marie Test".to_string()));
        assert_eq!(record.planning_manager, Some("Jean Demo".to_string()));
        assert_eq!(record.urban_planning_manager, Some("Jean Demo".to_string()));
    }

    #[test]
    fn test_borough_csv_record() {
        let record = BoroughCsvRecord {
            code: "1234567890".to_string(),
            name: "Borough-Test-Example".to_string(),
            municipality_name: Some("Ville-Test-Example".to_string()),
            municipality_code: Some("12345".to_string()),
            physical_address_line1: Some("789, boulevard Test-Borough".to_string()),
            physical_address_line2: None,
            postal_address_line1: Some("789, boulevard Test-Borough".to_string()),
            postal_address_line2: None,
            postal_code: Some("T2T2T2".to_string()),
            phone: Some("555-TEST-ARR".to_string()),
            fax: Some("555-TEST-FAX".to_string()),
            email: Some("contact@test-borough.example".to_string()),
            region: Some("Region-Test-Example (06)".to_string()),
            mrc: Some("MRC-Test-Fictional (661)".to_string()),
            outside_aboriginal_mrc: None,
            metropolitan_community: Some("Community-Test-Example".to_string()),
            demonym: Some("Test-Residents".to_string()),
            website: Some("www.test-borough.example".to_string()),
            constitution_date: Some("2002-01-01".to_string()),
            election_date: Some("2025-11-02".to_string()),
            president: Some("Martin Testeur".to_string()),
            director: Some("Sylvie Exemple".to_string()),
            councillor_01: Some("C1".to_string()),
            councillor_02: Some("C2".to_string()),
            councillor_03: Some("C3".to_string()),
            councillor_04: Some("C4".to_string()),
            councillor_05: Some("C5".to_string()),
            councillor_06: Some("C6".to_string()),
            councillor_07: Some("C7".to_string()),
            councillor_08: Some("C8".to_string()),
            councillor_09: Some("C9".to_string()),
            councillor_10: Some("C10".to_string()),
            councillor_11: Some("C11".to_string()),
            councillor_12: Some("C12".to_string()),
            councillor_13: Some("C13".to_string()),
            councillor_14: Some("C14".to_string()),
            councillor_15: Some("C15".to_string()),
            councillor_16: Some("C16".to_string()),
            councillor_17: Some("C17".to_string()),
            councillor_18: Some("C18".to_string()),
            councillor_19: Some("C19".to_string()),
            councillor_20: Some("C20".to_string()),
        };

        assert_eq!(record.code, "1234567890");
        assert_eq!(record.name, "Borough-Test-Example");
        assert_eq!(record.municipality_code, Some("12345".to_string()));
        assert_eq!(
            record.municipality_name,
            Some("Ville-Test-Example".to_string())
        );
        assert_eq!(record.postal_code, Some("T2T2T2".to_string()));
        assert_eq!(record.phone, Some("555-TEST-ARR".to_string()));
        assert_eq!(record.fax, Some("555-TEST-FAX".to_string()));
        assert_eq!(
            record.email,
            Some("contact@test-borough.example".to_string())
        );
        assert_eq!(record.region, Some("Region-Test-Example (06)".to_string()));
        assert_eq!(record.mrc, Some("MRC-Test-Fictional (661)".to_string()));
        assert_eq!(
            record.metropolitan_community,
            Some("Community-Test-Example".to_string())
        );
        assert_eq!(record.demonym, Some("Test-Residents".to_string()));
        assert_eq!(record.website, Some("www.test-borough.example".to_string()));
        assert_eq!(record.constitution_date, Some("2002-01-01".to_string()));
        assert_eq!(record.election_date, Some("2025-11-02".to_string()));
        assert_eq!(record.president, Some("Martin Testeur".to_string()));
        assert_eq!(record.director, Some("Sylvie Exemple".to_string()));
        assert_eq!(record.councillor_01, Some("C1".to_string()));
        assert_eq!(record.councillor_02, Some("C2".to_string()));
        assert_eq!(record.councillor_03, Some("C3".to_string()));
        assert_eq!(record.councillor_04, Some("C4".to_string()));
        assert_eq!(record.councillor_05, Some("C5".to_string()));
        assert_eq!(record.councillor_06, Some("C6".to_string()));
        assert_eq!(record.councillor_07, Some("C7".to_string()));
        assert_eq!(record.councillor_08, Some("C8".to_string()));
        assert_eq!(record.councillor_09, Some("C9".to_string()));
        assert_eq!(record.councillor_10, Some("C10".to_string()));
        assert_eq!(record.councillor_11, Some("C11".to_string()));
        assert_eq!(record.councillor_12, Some("C12".to_string()));
        assert_eq!(record.councillor_13, Some("C13".to_string()));
        assert_eq!(record.councillor_14, Some("C14".to_string()));
        assert_eq!(record.councillor_15, Some("C15".to_string()));
        assert_eq!(record.councillor_16, Some("C16".to_string()));
        assert_eq!(record.councillor_17, Some("C17".to_string()));
        assert_eq!(record.councillor_18, Some("C18".to_string()));
        assert_eq!(record.councillor_19, Some("C19".to_string()));
        assert_eq!(record.councillor_20, Some("C20".to_string()));
    }

    #[test]
    fn test_geojson_deserialization() {
        // Test that we can deserialize GeoJSON directly into our record
        let json_with_geojson = r#"{
            "id": 123,
            "code": "12345",
            "name": "Test Municipality",
            "geog": {
                "type": "MultiPolygon",
                "coordinates": [
                    [
                        [
                            [0.0, 0.0],
                            [10.0, 0.0],
                            [10.0, 10.0],
                            [0.0, 10.0],
                            [0.0, 0.0]
                        ],
                        [
                            [2.0, 2.0],
                            [8.0, 2.0],
                            [8.0, 8.0],
                            [2.0, 8.0],
                            [2.0, 2.0]
                        ]
                    ]
                ]
            }
        }"#;

        let record: DbMunicipalityRecord = serde_json::from_str(json_with_geojson).unwrap();

        if let Some(multipolygon) = &record.geog {
            assert_eq!(multipolygon.0.len(), 1);
            assert_eq!(multipolygon.0[0].exterior().points().count(), 5);
            assert_eq!(multipolygon.0[0].interiors().len(), 1);
        } else {
            panic!("Expected a MultiPolygon geometry from GeoJSON");
        }
    }

    #[test]
    fn test_null_geometry_deserialization() {
        // Test that null geometry deserializes correctly
        let json_with_null_geog = r#"{
            "id": 456,
            "code": "12345",
            "name": "Test Municipality",
            "geog": null
        }"#;

        let record: DbMunicipalityRecord = serde_json::from_str(json_with_null_geog).unwrap();
        assert!(record.geog.is_none());
    }

    #[test]
    fn test_geojson_serialization() {
        // Create a record with a MultiPolygon
        let multipolygon = create_test_multipolygon();

        let record = DbMunicipalityRecord {
            id: Some(123),
            code: "12345".to_string(),
            name: "Test Municipality".to_string(),
            code_int: None,
            physical_address_line1: None,
            physical_address_line2: None,
            postal_address_line1: None,
            postal_address_line2: None,
            postal_code: None,
            email: None,
            website: None,
            phone: None,
            fax: None,
            designation_code: None,
            designation: None,
            demonym: None,
            administrative_region: None,
            census_division: None,
            mrc: None,
            mrc_id: None,
            regional_administration: None,
            outside_aboriginal_mrc: None,
            constitution_date: None,
            regime_change_date: None,
            area_km2: None,
            decreed_population: None,
            next_election_date: None,
            election_type: None,
            election_type_description: None,
            election_mode: None,
            election_mode_description: None,
            territorial_division: None,
            metropolitan_community: None,
            constituencies: None,
            terrestrial_area: None,
            mayor: None,
            councillors: None,
            director_general: None,
            public_security_director: None,
            treasurer: None,
            clerk: None,
            secretary_treasurer: None,
            police_director: None,
            fire_director: None,
            recreation_director: None,
            public_works_director: None,
            emergency_coordinator: None,
            urban_planning_manager: None,
            communications_director: None,
            permits_manager: None,
            building_inspector: None,
            geog: Some(multipolygon),
            created_at: None,
            updated_at: None,
        };

        // Serialize to JSON
        let serialized = serde_json::to_string(&record).unwrap();

        // Check if serialized string contains expected geometry
        assert!(serialized.contains(r#""geog":"#));

        // Deserialize back to verify roundtrip
        let deserialized: DbMunicipalityRecord = serde_json::from_str(&serialized).unwrap();

        // Verify the geometry was preserved
        assert!(deserialized.geog.is_some());
        let geom = deserialized.geog.unwrap();
        assert_eq!(geom.0.len(), 1);
        assert_eq!(geom.0[0].exterior().points().count(), 5);
        assert_eq!(geom.0[0].interiors().len(), 1);
    }
}
