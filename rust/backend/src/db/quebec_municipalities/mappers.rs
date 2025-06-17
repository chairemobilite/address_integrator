use shared::types::quebec_municipalities::{
    BoroughCsvRecord, DbBoroughRecord, DbMrcRecord, DbMunicipalityRecord, MrcCsvRecord,
    MunicipalityCsvRecord,
};
use sqlx::{Pool, Postgres, Row};
use std::collections::HashMap;

// Helper function to parse MRC name and code from format "Name (code)"
pub fn parse_mrc_name_code(mrc_field: &str) -> Option<(String, String)> {
    // Look for pattern "Name (XXX)" where XXX can be alphanumeric
    if let Some(open_paren) = mrc_field.rfind(" (") {
        let name_part = &mrc_field[..open_paren];
        let code_part = &mrc_field[open_paren + 2..];

        if let Some(close_paren) = code_part.find(')') {
            let code = &code_part[..close_paren];
            // Accept any non-empty code (both numeric like "460" and alphanumeric like "AR020")
            if !code.is_empty() {
                return Some((name_part.trim().to_string(), code.to_string()));
            }
        }
    }
    None
}

// Function to create MRC lookup map
pub async fn create_mrc_lookup(
    pool: &Pool<Postgres>,
    schema: &str,
    table_name: &str,
) -> Result<HashMap<String, i32>, sqlx::Error> {
    let mut lookup = HashMap::new();

    let query = format!(
        "SELECT id, name, code FROM \"{}\".\"{}\"",
        schema, table_name
    );

    let rows = sqlx::query(&query).fetch_all(pool).await?;

    for row in rows {
        let id: i32 = row.get("id");
        let name: String = row.get("name");
        let code: String = row.get("code");

        // Create lookup key in the format "Name (code)"
        let key = format!("{} ({})", name, code);
        lookup.insert(key, id);
    }
    Ok(lookup)
}

// Function to create municipality lookup map
pub async fn create_municipality_lookup(
    pool: &Pool<Postgres>,
    schema: &str,
    table_name: &str,
) -> Result<HashMap<String, i32>, sqlx::Error> {
    let mut lookup = HashMap::new();

    let query = format!(
        "SELECT id, name, code FROM \"{}\".\"{}\"",
        schema, table_name
    );
    let rows = sqlx::query(&query).fetch_all(pool).await?;

    for row in rows {
        let id: i32 = row.get("id");
        let name: String = row.get("name");
        let code: String = row.get("code");

        // Create lookups by both name and code
        lookup.insert(name, id);
        lookup.insert(code, id);
    }

    Ok(lookup)
}

pub fn map_municipality_csv_to_db(
    csv_record: MunicipalityCsvRecord,
    mrc_lookup: &HashMap<String, i32>,
) -> DbMunicipalityRecord {
    // Parse MRC to get ID - use name-only matching
    let mrc_id = csv_record.mrc.as_ref().and_then(|mrc_field| {
        // Strategy 1: Direct lookup (unlikely to work but quick to try)
        if let Some(id) = mrc_lookup.get(mrc_field) {
            return Some(*id);
        }

        // Strategy 2: Name-only matching
        if let Some((mrc_name, _code)) = parse_mrc_name_code(mrc_field) {
            // Remove "MRC " prefix if present
            let clean_csv_name = mrc_name.strip_prefix("MRC ").unwrap_or(&mrc_name);

            // Try to find by name similarity in the lookup table
            for (lookup_key, lookup_id) in mrc_lookup {
                if let Some((lookup_name, _lookup_code)) = parse_mrc_name_code(lookup_key) {
                    // Compare names only (case-insensitive, exact match)
                    if clean_csv_name.to_lowercase() == lookup_name.to_lowercase() {
                        return Some(*lookup_id);
                    }
                }
            }

            // If exact match fails, try partial matching
            for (lookup_key, lookup_id) in mrc_lookup {
                if let Some((lookup_name, _lookup_code)) = parse_mrc_name_code(lookup_key) {
                    let clean_csv_lower = clean_csv_name.to_lowercase();
                    let lookup_name_lower = lookup_name.to_lowercase();

                    // Try partial matching - either name contains the other
                    if clean_csv_lower.contains(&lookup_name_lower)
                        || lookup_name_lower.contains(&clean_csv_lower)
                    {
                        return Some(*lookup_id);
                    }
                }
            }
        }

        None
    });

    // Aggregate councillors from councillor_01-councillor_20 fields
    let councillors: Vec<String> = [
        csv_record.councillor_01,
        csv_record.councillor_02,
        csv_record.councillor_03,
        csv_record.councillor_04,
        csv_record.councillor_05,
        csv_record.councillor_06,
        csv_record.councillor_07,
        csv_record.councillor_08,
        csv_record.councillor_09,
        csv_record.councillor_10,
        csv_record.councillor_11,
        csv_record.councillor_12,
        csv_record.councillor_13,
        csv_record.councillor_14,
        csv_record.councillor_15,
        csv_record.councillor_16,
        csv_record.councillor_17,
        csv_record.councillor_18,
        csv_record.councillor_19,
        csv_record.councillor_20,
    ]
    .into_iter()
    .filter_map(|c| c.filter(|s| !s.trim().is_empty()))
    .collect();

    let councillors_option = if councillors.is_empty() {
        None
    } else {
        Some(councillors)
    };

    // Parse code_int
    let code_int = csv_record.code.parse::<i32>().ok();

    DbMunicipalityRecord {
        id: None, // Auto-generated
        code: csv_record.code,
        code_int,
        name: csv_record.name,
        physical_address_line1: csv_record.physical_address_line1,
        physical_address_line2: csv_record.physical_address_line2,
        postal_address_line1: csv_record.postal_address_line1,
        postal_address_line2: csv_record.postal_address_line2,
        postal_code: csv_record.postal_code,
        email: csv_record.email,
        website: csv_record.website,
        phone: csv_record.phone,
        fax: csv_record.fax,
        designation_code: csv_record.designation_code,
        designation: csv_record.designation,
        demonym: csv_record.demonym,
        administrative_region: csv_record.administrative_region,
        census_division: csv_record.census_division,
        mrc: csv_record.mrc,
        mrc_id,
        regional_administration: csv_record.regional_administration,
        outside_aboriginal_mrc: csv_record.outside_aboriginal_mrc,
        constitution_date: csv_record.constitution_date,
        regime_change_date: csv_record.regime_change_date,
        area_km2: csv_record.area_km2,
        decreed_population: csv_record.decreed_population,
        next_election_date: csv_record.next_election_date,
        election_type: csv_record.election_type,
        election_type_description: csv_record.election_type_description,
        election_mode: csv_record.election_mode,
        election_mode_description: csv_record.election_mode_description,
        territorial_division: csv_record.territorial_division,
        metropolitan_community: csv_record.metropolitan_community,
        constituencies: csv_record.constituencies,
        terrestrial_area: csv_record.terrestrial_area,
        mayor: csv_record.mayor,
        councillors: councillors_option,
        director_general: csv_record.director_general,
        public_security_director: csv_record.public_security_director,
        treasurer: csv_record.treasurer,
        clerk: csv_record.clerk,
        secretary_treasurer: csv_record.secretary_treasurer,
        police_director: csv_record.police_director,
        fire_director: csv_record.fire_director,
        recreation_director: csv_record.recreation_director,
        public_works_director: csv_record.public_works_director,
        emergency_coordinator: csv_record.emergency_coordinator,
        urban_planning_manager: csv_record.urban_planning_manager,
        communications_director: csv_record.communications_director,
        permits_manager: csv_record.permits_manager,
        building_inspector: csv_record.building_inspector,
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

pub fn map_mrc_csv_to_db(csv_record: MrcCsvRecord) -> DbMrcRecord {
    DbMrcRecord {
        id: None, // Auto-generated
        code: csv_record.code,
        name: csv_record.name,
        physical_address_line1: csv_record.physical_address_line1,
        physical_address_line2: csv_record.physical_address_line2,
        postal_address_line1: csv_record.postal_address_line1,
        postal_address_line2: csv_record.postal_address_line2,
        postal_code: csv_record.postal_code,
        phone: csv_record.phone,
        fax: csv_record.fax,
        email: csv_record.email,
        website: csv_record.website,
        constitution_date: csv_record.constitution_date,
        population: csv_record.population,
        region: csv_record.region,
        designation_code: csv_record.designation_code,
        designation_description: csv_record.designation_description,
        total_area: csv_record.total_area,
        terrestrial_area: csv_record.terrestrial_area,
        president: csv_record.president,
        prefect: csv_record.prefect,
        treasurer: csv_record.treasurer,
        secretary_treasurer: csv_record.secretary_treasurer,
        planning_manager: csv_record.planning_manager,
        urban_planning_manager: csv_record.urban_planning_manager,
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

pub fn map_borough_csv_to_db(
    csv_record: BoroughCsvRecord,
    municipality_lookup: &HashMap<String, i32>,
) -> DbBoroughRecord {
    // Get municipality ID by code
    let municipality_id = csv_record
        .municipality_code
        .as_ref()
        .and_then(|code| municipality_lookup.get(code))
        .copied();

    // Aggregate councillors from councillor_01-councillor_20 fields
    let councillors: Vec<String> = [
        csv_record.councillor_01,
        csv_record.councillor_02,
        csv_record.councillor_03,
        csv_record.councillor_04,
        csv_record.councillor_05,
        csv_record.councillor_06,
        csv_record.councillor_07,
        csv_record.councillor_08,
        csv_record.councillor_09,
        csv_record.councillor_10,
        csv_record.councillor_11,
        csv_record.councillor_12,
        csv_record.councillor_13,
        csv_record.councillor_14,
        csv_record.councillor_15,
        csv_record.councillor_16,
        csv_record.councillor_17,
        csv_record.councillor_18,
        csv_record.councillor_19,
        csv_record.councillor_20,
    ]
    .into_iter()
    .filter_map(|c| c.filter(|s| !s.trim().is_empty()))
    .collect();

    let councillors_option = if councillors.is_empty() {
        None
    } else {
        Some(councillors)
    };

    DbBoroughRecord {
        id: None, // Auto-generated
        code: csv_record.code,
        name: csv_record.name,
        municipality_name: csv_record.municipality_name,
        municipality_code: csv_record.municipality_code,
        municipality_id,
        physical_address_line1: csv_record.physical_address_line1,
        physical_address_line2: csv_record.physical_address_line2,
        postal_address_line1: csv_record.postal_address_line1,
        postal_address_line2: csv_record.postal_address_line2,
        postal_code: csv_record.postal_code,
        phone: csv_record.phone,
        fax: csv_record.fax,
        email: csv_record.email,
        region: csv_record.region,
        mrc: csv_record.mrc,
        outside_aboriginal_mrc: csv_record.outside_aboriginal_mrc,
        metropolitan_community: csv_record.metropolitan_community,
        demonym: csv_record.demonym,
        website: csv_record.website,
        constitution_date: csv_record.constitution_date,
        election_date: csv_record.election_date,
        president: csv_record.president,
        director: csv_record.director,
        councillors: councillors_option,
        geog: None, // Geographic data is imported separately from spatial files (e.g., shapefiles)
        created_at: None, // Set by database
        updated_at: None, // Set by database
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mrc_name_code() {
        // Test valid format with numeric code
        let result = parse_mrc_name_code("La Vallée-de-la-Gatineau (083)");
        assert_eq!(
            result,
            Some(("La Vallée-de-la-Gatineau".to_string(), "083".to_string()))
        );

        // Test with alphanumeric code
        let result = parse_mrc_name_code("Le Rocher-Percé (AR020)");
        assert_eq!(
            result,
            Some(("Le Rocher-Percé".to_string(), "AR020".to_string()))
        );

        // Test with spaces
        let result = parse_mrc_name_code("Les Maskoutains (055)");
        assert_eq!(
            result,
            Some(("Les Maskoutains".to_string(), "055".to_string()))
        );

        // Test invalid format
        let result = parse_mrc_name_code("Invalid format");
        assert_eq!(result, None);

        // Test empty code
        let result = parse_mrc_name_code("Test ()");
        assert_eq!(result, None);
    }
}
