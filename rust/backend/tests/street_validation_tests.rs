mod common;

use backend::cli::street_validation::models::AllStreetNames;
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
        street_data.combined_streets.len(),
        municipality_code
    );
    println!(
        "Loaded {} street validations for municipality {}",
        street_data.street_validations.len(),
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
        "Rue Sainte-Catherine".to_string(),
        "Boulevard René-Lévesque".to_string(),
    ];

    // Create a sample street data object with sources
    let mut street_data = AllStreetNames {
        property_registry: Vec::new(),
        openstreetmap: Vec::new(),
        adresses_quebec: Vec::new(),
        stat_can_oda: Vec::new(),
        quebec_odonyms: Vec::new(),
        dgeq: Vec::new(),
    };

    // Add sample data to each source
    // Property Registry
    street_data
        .property_registry
        .push(PropertyRegistryStreetName {
            municipality_code,
            street_name: "RUE SAINTE-CATHERINE".to_string(),
            id_provincs: None,
        });
    street_data
        .property_registry
        .push(PropertyRegistryStreetName {
            municipality_code,
            street_name: "BOULEVARD RENE-LEVESQUE".to_string(),
            id_provincs: None,
        });

    // OpenStreetMap
    street_data.openstreetmap.push(OsmStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
        alt_names: vec!["Sainte-Catherine Street".to_string()],
        osm_ids: None,
    });
    street_data.openstreetmap.push(OsmStreetName {
        municipality_code,
        street_name: "Boulevard René-Lévesque".to_string(),
        alt_names: vec!["René-Lévesque Boulevard".to_string()],
        osm_ids: Some(vec!["way/1234567890".to_string()]),
    });

    // Quebec Odonyms
    street_data.quebec_odonyms.push(QuebecOdonymStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
    });
    street_data.quebec_odonyms.push(QuebecOdonymStreetName {
        municipality_code,
        street_name: "Boulevard René-Lévesque".to_string(),
    });

    // DGEQ
    street_data.dgeq.push(DgeqStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
        dgeq_odonym_no_sequence: 12345,
    });
    street_data.dgeq.push(DgeqStreetName {
        municipality_code,
        street_name: "Boulevard René-Lévesque".to_string(),
        dgeq_odonym_no_sequence: 67890,
    });

    // Adresses Quebec
    street_data.adresses_quebec.push(AdressesQuebecStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
        idrtes: None,
    });
    street_data.adresses_quebec.push(AdressesQuebecStreetName {
        municipality_code,
        street_name: "Boulevard René-Lévesque".to_string(),
        idrtes: Some(vec!["1234567890".to_string()]),
    });

    // Statistics Canada
    street_data.stat_can_oda.push(StatCanOdaStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
        street_ids: None,
    });
    street_data.stat_can_oda.push(StatCanOdaStreetName {
        municipality_code,
        street_name: "Boulevard René-Lévesque".to_string(),
        street_ids: Some(vec![1234567890]),
    });

    // Load existing street data
    let existing_data = load_municipality_street_data(municipality_code)
        .await
        .expect("Failed to load existing street data");

    // Create a street name comparer - use the synchronous test version for unit tests
    let comparer = backend::utils::street_name_comparison::create_test_comparer();

    // Process the perfect matches
    let result = process_perfect_matches(
        &streets,
        &street_data,
        &comparer,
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
    // Create a sample street data object with sources
    let mut street_data = AllStreetNames {
        property_registry: Vec::new(),
        openstreetmap: Vec::new(),
        adresses_quebec: Vec::new(),
        stat_can_oda: Vec::new(),
        quebec_odonyms: Vec::new(),
        dgeq: Vec::new(),
    };

    let municipality_code = 66023;

    // Add sample data to each source
    // Property Registry (all caps)
    street_data
        .property_registry
        .push(PropertyRegistryStreetName {
            municipality_code,
            street_name: "RUE SAINTE-CATHERINE".to_string(),
            id_provincs: None,
        });

    // OpenStreetMap (proper case)
    street_data.openstreetmap.push(OsmStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
        alt_names: Vec::new(),
        osm_ids: None,
    });

    // Quebec Odonyms (official source, proper case)
    street_data.quebec_odonyms.push(QuebecOdonymStreetName {
        municipality_code,
        street_name: "Rue Sainte-Catherine".to_string(),
    });

    // Test finding the original name
    let result = find_original_street_name("rue sainte-catherine", &street_data);

    assert!(result.is_ok(), "Failed to find original street name");
    assert_eq!(
        result.unwrap(),
        "Rue Sainte-Catherine",
        "Should return the properly capitalized name from Quebec Odonyms"
    );

    // Test with only Property Registry available (should return error)
    let limited_data = AllStreetNames {
        property_registry: street_data.property_registry.clone(),
        openstreetmap: Vec::new(),
        adresses_quebec: Vec::new(),
        stat_can_oda: Vec::new(),
        quebec_odonyms: Vec::new(),
        dgeq: Vec::new(),
    };

    let result = find_original_street_name("rue sainte-catherine", &limited_data);

    assert!(
        result.is_err(),
        "Should return error when only Property Registry is available"
    );
    assert!(
        result.unwrap_err().contains("all-caps"),
        "Error should mention all-caps"
    );
}
