mod common;
use std::collections::HashMap;

use backend::cli::street_validation::models::{
    AllParsedStreetNamesByDataSource, AllStreetNamesByDataSource,
};
use backend::cli::street_validation::persistence::load_municipality_street_data;
use backend::cli::street_validation::street_processing::{
    find_original_street_name, process_perfect_matches,
};
use backend::db::adresses_quebec::queries::AdressesQuebecStreetName;
use backend::db::dgeq::queries::DgeqStreetName;
use backend::db::openstreetmap::queries::OsmStreetName;
use backend::db::property_registry::queries::PropertyRegistryStreetName;
use backend::db::quebec_odonyms::queries::QuebecOdonymStreetName;
use backend::db::stat_can_oda::queries::StatCanOdaStreetName;
use backend::utils::street_names::parse_street_name;

#[tokio::test]
async fn test_load_municipality_street_data() {
    // Skip if integration tests are disabled
    if std::env::var("RUN_INTEGRATION_TESTS")
        .map(|val| val != "true")
        .unwrap_or(true)
    {
        println!("Skipping integration test (set RUN_INTEGRATION_TESTS=true to run)");
        return;
    }

    // Use the production pool instead of the test pool
    let pool = common::create_production_pool().await;

    // Set the pool as the current connection for the test
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .expect("Failed to connect to database");

    // Test municipality code (use a real one from your database)
    let municipality_code = 66023; // Example: Montreal

    // Load the street data
    let result = load_municipality_street_data(municipality_code).await;

    // Verify the result
    assert!(result.is_ok(), "Failed to load municipality street data");

    let street_data = result.unwrap();
    println!(
        "Loaded {} combined streets for municipality {}",
        street_data.combined_streets_by_normalized_name.len(),
        municipality_code
    );
    println!(
        "Loaded {} street validations for municipality {}",
        street_data.street_validations_by_old_normalized.len(),
        municipality_code
    );

    // Close the pool when done
    pool.close().await;
}

#[tokio::test]
async fn test_process_perfect_matches() {
    // Skip if integration tests are disabled
    if std::env::var("RUN_INTEGRATION_TESTS")
        .map(|val| val != "true")
        .unwrap_or(true)
    {
        println!("Skipping integration test (set RUN_INTEGRATION_TESTS=true to run)");
        return;
    }

    // Use the production pool
    let pool = common::create_production_pool().await;

    // Set the pool as the current connection for the test
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .expect("Failed to connect to database");

    // Test municipality code
    let municipality_code = 66023; // Example: Montreal

    // Create a sample set of street names
    let streets = vec![
        "rue sainte-catherine".to_string(),
        "boulevard rene-levesque".to_string(),
    ];

    // Create a sample street data object with sources
    let mut street_data = AllStreetNamesByDataSource {
        property_registry: HashMap::new(),
        openstreetmap: HashMap::new(),
        aq_geo_routes: HashMap::new(),
        stat_can_oda: HashMap::new(),
        quebec_odonyms: HashMap::new(),
        dgeq: HashMap::new(),
    };

    // Add sample data to each source
    // Property Registry
    street_data.property_registry.insert(
        "rue sainte-catherine".to_string(),
        PropertyRegistryStreetName {
            municipality_code,
            street_name: "RUE SAINTE-CATHERINE".to_string(),
            id_provincs: None,
        },
    );
    street_data.property_registry.insert(
        "boulevard rene-levesque".to_string(),
        PropertyRegistryStreetName {
            municipality_code,
            street_name: "BOULEVARD RENE-LEVESQUE".to_string(),
            id_provincs: None,
        },
    );

    // OpenStreetMap
    street_data.openstreetmap.insert(
        "rue sainte-catherine".to_string(),
        OsmStreetName {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            alt_names: vec!["Sainte-Catherine Street".to_string()],
            osm_ids: None,
        },
    );
    street_data.openstreetmap.insert(
        "boulevard rene-levesque".to_string(),
        OsmStreetName {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            alt_names: vec!["René-Lévesque Boulevard".to_string()],
            osm_ids: Some(vec!["way/1234567890".to_string()]),
        },
    );

    // Quebec Odonyms
    street_data.quebec_odonyms.insert(
        "rue sainte-catherine".to_string(),
        QuebecOdonymStreetName {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
        },
    );
    street_data.quebec_odonyms.insert(
        "boulevard rene-levesque".to_string(),
        QuebecOdonymStreetName {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
        },
    );

    // DGEQ
    street_data.dgeq.insert(
        "rue sainte-catherine".to_string(),
        DgeqStreetName {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            dgeq_odonym_no_sequence: 12345,
        },
    );
    street_data.dgeq.insert(
        "boulevard rene-levesque".to_string(),
        DgeqStreetName {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            dgeq_odonym_no_sequence: 67890,
        },
    );

    // Adresses Quebec
    street_data.aq_geo_routes.insert(
        "rue sainte-catherine".to_string(),
        AdressesQuebecStreetName {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            idrtes: None,
        },
    );
    street_data.aq_geo_routes.insert(
        "boulevard rene-levesque".to_string(),
        AdressesQuebecStreetName {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            idrtes: Some(vec!["1234567890".to_string()]),
        },
    );

    // Statistics Canada
    street_data.stat_can_oda.insert(
        "rue sainte-catherine".to_string(),
        StatCanOdaStreetName {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            street_ids: None,
        },
    );
    street_data.stat_can_oda.insert(
        "boulevard rene-levesque".to_string(),
        StatCanOdaStreetName {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            street_ids: Some(vec![1234567890]),
        },
    );

    // Create parsed street names
    let mut all_parsed_street_names_by_data_source: AllParsedStreetNamesByDataSource =
        HashMap::new();

    let all_street_names_by_data_source = AllStreetNamesByDataSource {
        property_registry: street_data.property_registry.clone(),
        openstreetmap: street_data.openstreetmap.clone(),
        aq_geo_routes: street_data.aq_geo_routes.clone(),
        stat_can_oda: street_data.stat_can_oda.clone(),
        quebec_odonyms: street_data.quebec_odonyms.clone(),
        dgeq: street_data.dgeq.clone(),
    };

    // Parse and add street names for each source
    for (source_name, _) in [
        (
            "Property Registry",
            &street_data.property_registry as &dyn std::any::Any,
        ),
        (
            "OpenStreetMap",
            &street_data.openstreetmap as &dyn std::any::Any,
        ),
        (
            "Quebec Odonyms",
            &street_data.quebec_odonyms as &dyn std::any::Any,
        ),
        ("DGEQ", &street_data.dgeq as &dyn std::any::Any),
        (
            "AQ Geo Routes",
            &street_data.aq_geo_routes as &dyn std::any::Any,
        ),
        (
            "Statistics Canada ODA",
            &street_data.stat_can_oda as &dyn std::any::Any,
        ),
    ] {
        let mut parsed_streets = HashMap::new();

        // Parse the test streets
        for street_name in &["rue sainte-catherine", "boulevard rene-levesque"] {
            let original_name = match source_name {
                "Property Registry" => "RUE SAINTE-CATHERINE",
                "OpenStreetMap" => "Rue Sainte-Catherine",
                "Quebec Odonyms" => "Rue Sainte-Catherine",
                "DGEQ" => "Rue Sainte-Catherine",
                "AQ Geo Routes" => "Rue Sainte-Catherine",
                "Statistics Canada ODA" => "Rue Sainte-Catherine",
                _ => "Rue Sainte-Catherine",
            };

            if let Ok(parsed) = parse_street_name(original_name, municipality_code) {
                parsed_streets.insert(street_name.to_string(), parsed);
            }
        }

        all_parsed_street_names_by_data_source.insert(source_name.to_string(), parsed_streets);
    }

    // Load existing street data
    let existing_data = load_municipality_street_data(municipality_code)
        .await
        .expect("Failed to load existing street data");

    // Process the perfect matches
    let result = process_perfect_matches(
        &streets,
        &all_parsed_street_names_by_data_source,
        &all_street_names_by_data_source,
        municipality_code,
        &existing_data,
    )
    .await;

    assert!(result.is_ok(), "Failed to process perfect matches");

    // Close the pool when done
    pool.close().await;
}

#[test]
fn test_find_original_street_name() {
    // Create a sample parsed street names data structure
    let mut all_parsed_street_names: AllParsedStreetNamesByDataSource = HashMap::new();

    let municipality_code = 66023;

    // Create parsed street names for different sources
    let mut property_registry_streets = HashMap::new();
    let mut quebec_odonyms_streets = HashMap::new();
    let mut osm_streets = HashMap::new();

    // Parse street names for each source
    if let Ok(parsed_pr) = parse_street_name("RUE SAINTE-CATHERINE", municipality_code) {
        property_registry_streets.insert("rue sainte-catherine".to_string(), parsed_pr);
    }

    if let Ok(parsed_qo) = parse_street_name("Rue Sainte-Catherine", municipality_code) {
        quebec_odonyms_streets.insert("rue sainte-catherine".to_string(), parsed_qo);
    }

    if let Ok(parsed_osm) = parse_street_name("Rue Sainte-Catherine", municipality_code) {
        osm_streets.insert("rue sainte-catherine".to_string(), parsed_osm);
    }

    // Add to the main structure
    all_parsed_street_names.insert("Property Registry".to_string(), property_registry_streets);
    all_parsed_street_names.insert("Quebec Odonyms".to_string(), quebec_odonyms_streets);
    all_parsed_street_names.insert("OpenStreetMap".to_string(), osm_streets);

    // Test finding the original name
    let result = find_original_street_name("rue sainte-catherine", &all_parsed_street_names);

    assert!(result.is_ok(), "Failed to find original street name");
    assert_eq!(
        result.unwrap(),
        "Rue Sainte-Catherine",
        "Should return the properly capitalized name from Quebec Odonyms"
    );

    // Test with only Property Registry available (should return error)
    let mut limited_data: AllParsedStreetNamesByDataSource = HashMap::new();
    limited_data.insert(
        "Property Registry".to_string(),
        all_parsed_street_names
            .get("Property Registry")
            .unwrap()
            .clone(),
    );

    let result = find_original_street_name("rue sainte-catherine", &limited_data);

    assert!(
        result.is_err(),
        "Should return error when only Property Registry is available"
    );
}
