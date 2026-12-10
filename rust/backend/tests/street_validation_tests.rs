mod common;
use std::collections::{HashMap, HashSet};

use backend::cli::street_validation::combine_data_manager::get_combined_group_for_municipality;
use backend::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use backend::cli::street_validation::street_processing::{
    find_original_name, process_perfect_matches,
};
use backend::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use backend::db::combined::streets_crud::get_combined_streets_by_municipality;
use backend::db::dgeq::queries::DgeqStreet;
use backend::db::openstreetmap::queries::OsmStreet;
use backend::db::property_registry::queries::PropertyRegistryStreet;
use backend::db::quebec_odonyms::queries::QuebecOdonymStreet;
use backend::db::rqa::queries::RqaStreet;
use backend::db::stat_can_oda::queries::StatCanOdaStreet;
use backend::utils::street_names::parse_street;

#[tokio::test]
async fn test_get_combined_group_for_municipality() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Test municipality code (use a real one from your database)
    let municipality_code = 66023; // Example: Montreal

    // Load the street data
    let result = get_combined_group_for_municipality(municipality_code).await;

    // Close the pool when done
    pool.close().await;

    // Verify the result
    assert!(result.is_ok(), "Failed to load municipality street data");

    let street_data = result.unwrap();
    println!(
        "Loaded {} combined streets for municipality {}",
        street_data.combined_streets_by_normalized.len(),
        municipality_code
    );
    println!(
        "Loaded {} street validations for municipality {}",
        street_data.validations_simplified_by_old_normalized.len(),
        municipality_code
    );
}

#[tokio::test]
async fn test_process_perfect_matches() {
    skip_if_no_integration_tests!();

    let pool = common::create_test_pool().await;

    // Municipality of this test only: its streets are saved, then deleted
    let municipality_code = 98788;
    common::ensure_test_municipality_exists(&pool, municipality_code)
        .await
        .unwrap();

    // Create a sample set of street names
    let streets = vec![
        "rue sainte-catherine".to_string(),
        "boulevard rene-levesque".to_string(),
    ];

    // Create a sample street data object with sources
    let mut street_data = AllStreetsByDataSource {
        property_registry: HashMap::new(),
        openstreetmap: HashMap::new(),
        rqa: HashMap::new(),
        rqrr: HashMap::new(),
        stat_can_oda: HashMap::new(),
        quebec_odonyms: HashMap::new(),
        dgeq: HashMap::new(),
    };

    // Add sample data to each source
    // Property Registry
    street_data.property_registry.insert(
        "rue sainte-catherine".to_string(),
        PropertyRegistryStreet {
            municipality_code,
            street_name: "RUE SAINTE-CATHERINE".to_string(),
            id_provincs: None,
        },
    );
    street_data.property_registry.insert(
        "boulevard rene-levesque".to_string(),
        PropertyRegistryStreet {
            municipality_code,
            street_name: "BOULEVARD RENE-LEVESQUE".to_string(),
            id_provincs: None,
        },
    );

    // OpenStreetMap
    street_data.openstreetmap.insert(
        "rue sainte-catherine".to_string(),
        OsmStreet {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            alt_names: vec!["Sainte-Catherine Street".to_string()],
            osm_ids: None,
        },
    );
    street_data.openstreetmap.insert(
        "boulevard rene-levesque".to_string(),
        OsmStreet {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            alt_names: vec!["René-Lévesque Boulevard".to_string()],
            osm_ids: Some(vec!["way/1234567890".to_string()]),
        },
    );

    // Quebec Odonyms
    street_data.quebec_odonyms.insert(
        "rue sainte-catherine".to_string(),
        QuebecOdonymStreet {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
        },
    );
    street_data.quebec_odonyms.insert(
        "boulevard rene-levesque".to_string(),
        QuebecOdonymStreet {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
        },
    );

    // DGEQ
    street_data.dgeq.insert(
        "rue sainte-catherine".to_string(),
        DgeqStreet {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            dgeq_odonym_no_sequence: 12345,
            address_count: None,
        },
    );
    street_data.dgeq.insert(
        "boulevard rene-levesque".to_string(),
        DgeqStreet {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            dgeq_odonym_no_sequence: 67890,
            address_count: None,
        },
    );

    // RQA
    street_data.rqa.insert(
        "rue sainte-catherine".to_string(),
        RqaStreet {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            address_ids: None,
            address_count: None,
            latitude: None,
            longitude: None,
        },
    );
    street_data.rqa.insert(
        "boulevard rene-levesque".to_string(),
        RqaStreet {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            address_ids: Some(vec!["1234567890".to_string()]),
            address_count: None,
            latitude: Some(45.5),
            longitude: Some(-75.5),
        },
    );

    // Statistics Canada
    street_data.stat_can_oda.insert(
        "rue sainte-catherine".to_string(),
        StatCanOdaStreet {
            municipality_code,
            street_name: "Rue Sainte-Catherine".to_string(),
            address_ids: None,
        },
    );
    street_data.stat_can_oda.insert(
        "boulevard rene-levesque".to_string(),
        StatCanOdaStreet {
            municipality_code,
            street_name: "Boulevard René-Lévesque".to_string(),
            address_ids: Some(vec![1234567890]),
        },
    );

    // Create parsed street names
    let mut all_parsed_streets_by_data_source: AllParsedStreetsByDataSource = HashMap::new();

    let all_streets_by_data_source = AllStreetsByDataSource {
        property_registry: street_data.property_registry.clone(),
        openstreetmap: street_data.openstreetmap.clone(),
        rqa: street_data.rqa.clone(),
        rqrr: HashMap::new(),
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
        ("RQA", &street_data.rqa as &dyn std::any::Any),
        (
            "Statistics Canada ODA",
            &street_data.stat_can_oda as &dyn std::any::Any,
        ),
    ] {
        let mut parsed_streets = HashMap::new();

        // Parse the test streets
        for (street_name, name) in [
            ("rue sainte-catherine", "Rue Sainte-Catherine"),
            ("boulevard rene-levesque", "Boulevard René-Lévesque"),
        ] {
            // The property registry names are in uppercase
            let original_name = match source_name {
                "Property Registry" => name.to_uppercase(),
                _ => name.to_string(),
            };

            if let Ok(parsed) = parse_street(&original_name, municipality_code) {
                parsed_streets.insert(street_name.to_string(), parsed);
            }
        }

        all_parsed_streets_by_data_source.insert(source_name.to_string(), parsed_streets);
    }

    // Load existing street data
    let existing_data = get_combined_group_for_municipality(municipality_code)
        .await
        .expect("Failed to load existing street data");

    // Process the perfect matches
    let result = process_perfect_matches(
        &streets.into_iter().collect(),
        &all_parsed_streets_by_data_source,
        &all_streets_by_data_source,
        municipality_code,
        &existing_data,
        &HashSet::new(),
    )
    .await;

    let saved = get_combined_streets_by_municipality(municipality_code)
        .await
        .unwrap();
    for table in [
        get_full_combined_street_validations_table(),
        get_full_combined_streets_table(),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(municipality_code)
            .execute(&pool)
            .await
            .unwrap();
    }

    // Close the pool when done
    pool.close().await;

    assert_eq!(result.unwrap(), 2);
    let mut saved_names: Vec<&str> = saved.iter().map(|s| s.normalized.as_str()).collect();
    saved_names.sort_unstable();
    assert_eq!(
        saved_names,
        ["boulevard rene-levesque", "rue sainte-catherine"]
    );
}

#[test]
fn test_find_original_name() {
    // Create a sample parsed street names data structure
    let mut all_parsed_streets: AllParsedStreetsByDataSource = HashMap::new();

    let municipality_code = 66023;

    // Create parsed street names for different sources
    let mut property_registry_streets = HashMap::new();
    let mut quebec_odonyms_streets = HashMap::new();
    let mut osm_streets = HashMap::new();

    // Parse street names for each source
    if let Ok(parsed_pr) = parse_street("RUE SAINTE-CATHERINE", municipality_code) {
        property_registry_streets.insert("rue sainte-catherine".to_string(), parsed_pr);
    }

    if let Ok(parsed_qo) = parse_street("Rue Sainte-Catherine", municipality_code) {
        quebec_odonyms_streets.insert("rue sainte-catherine".to_string(), parsed_qo);
    }

    if let Ok(parsed_osm) = parse_street("Rue Sainte-Catherine", municipality_code) {
        osm_streets.insert("rue sainte-catherine".to_string(), parsed_osm);
    }

    // Add to the main structure
    all_parsed_streets.insert("Property Registry".to_string(), property_registry_streets);
    all_parsed_streets.insert("Quebec Odonyms".to_string(), quebec_odonyms_streets);
    all_parsed_streets.insert("OpenStreetMap".to_string(), osm_streets);

    // Test finding the original name
    let result = find_original_name("rue sainte-catherine", &all_parsed_streets);

    assert!(result.is_ok(), "Failed to find original street name");
    assert_eq!(
        result.unwrap(),
        "Rue Sainte-Catherine",
        "Should return the properly capitalized name from Quebec Odonyms"
    );
}
