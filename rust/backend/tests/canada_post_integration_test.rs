use anyhow::Result;
use backend::utils::canada_post::CanadaPostClient;
use shared::config;

/// Integration tests for Canada Post API
/// These tests require a valid CANADA_POST_API_KEY environment variable
/// and internet connectivity to test against the real Canada Post API

#[tokio::test]
async fn test_canada_post_find_known_address() -> Result<()> {
    // Skip test if no API key is available
    let api_key = config::get_env_value("CANADA_POST_API_KEY", "");
    if api_key.is_empty() || !runs_integration_tests() {
        println!(
            "Skipping Canada Post test - no API key provided, or RUN_INTEGRATION_TESTS is not true"
        );
        return Ok(());
    }

    let client = CanadaPostClient::new()?;

    // Test with a well-known Canadian address (Parliament Hill)
    let test_address = "111 Wellington St, Ottawa, ON";

    println!("Testing Canada Post API with address: {}", test_address);

    // Test the find_address method
    let find_response = client.find_address(test_address, None, None).await?;

    println!("Find response received:");
    println!(
        "  Items count: {:?}",
        find_response
            .items
            .as_ref()
            .map(|items| items.len())
            .unwrap_or(0)
    );

    if let Some(items) = &find_response.items {
        for (i, item) in items.iter().enumerate() {
            println!(
                "  Item {}: {}",
                i + 1,
                item.text.as_deref().unwrap_or("No text")
            );
            println!("    ID: {}", item.id.as_deref().unwrap_or("No ID"));
            println!(
                "    Description: {}",
                item.description.as_deref().unwrap_or("No description")
            );
        }

        // We only use the free find API, not the paid retrieve API
        println!("\nNote: Using only free 'find' API, not paid 'retrieve' API");
    }

    assert!(
        find_response.items.is_some(),
        "Should receive items from Canada Post API"
    );
    assert!(
        !find_response.items.as_ref().unwrap().is_empty(),
        "Should have at least one address result"
    );

    Ok(())
}

#[tokio::test]
async fn test_canada_post_validate_address_string() -> Result<()> {
    // Skip test if no API key is available
    let api_key = config::get_env_value("CANADA_POST_API_KEY", "");
    if api_key.is_empty() || !runs_integration_tests() {
        println!("Skipping Canada Post validation test - no API key provided");
        return Ok(());
    }

    let client = CanadaPostClient::new()?;

    // Test with known valid addresses
    let test_addresses = vec![
        "H0H 0H0",
        "1 Yonge St, Toronto, ON",
        "1000 Rue de la Gauchetiere O, Montreal, QC",
    ];

    for test_address in test_addresses {
        println!("\nTesting validation for: {}", test_address);

        let (is_valid, canada_post_response) = client.validate_address_string(test_address).await?;

        println!("  Valid: {}", is_valid);
        println!(
            "  Response: {}",
            canada_post_response.as_deref().unwrap_or("No response")
        );

        // For known valid addresses, we expect them to be found
        if is_valid {
            assert!(
                canada_post_response.is_some(),
                "Should have a response for valid address"
            );
        }
    }

    Ok(())
}

#[tokio::test]
async fn test_canada_post_quebec_address() -> Result<()> {
    // Skip test if no API key is available
    let api_key = config::get_env_value("CANADA_POST_API_KEY", "");
    if api_key.is_empty() || !runs_integration_tests() {
        println!("Skipping Canada Post Quebec test - no API key provided");
        return Ok(());
    }

    let client = CanadaPostClient::new()?;

    // Test with Quebec addresses similar to what we'd get from our formatter
    let test_addresses = vec![
        "123 Rue Principale, Les Îles-de-la-Madeleine, QC",
        "456 Boul. Saint-Laurent O, Montreal, QC",
        "789 Av. Cartier N, Quebec, QC",
    ];

    for test_address in test_addresses {
        println!("\nTesting Quebec address: {}", test_address);

        let (is_valid, canada_post_response) = client.validate_address_string(test_address).await?;

        println!("  Valid: {}", is_valid);
        println!(
            "  Response: {}",
            canada_post_response.as_deref().unwrap_or("No response")
        );

        // We don't assert validity here since these might not be real addresses
        // but we want to see what Canada Post returns
    }

    Ok(())
}

#[tokio::test]
async fn test_canada_post_with_formatted_address() -> Result<()> {
    // Skip test if no API key is available
    let api_key = config::get_env_value("CANADA_POST_API_KEY", "");
    if api_key.is_empty() || !runs_integration_tests() {
        println!("Skipping Canada Post formatted address test - no API key provided");
        return Ok(());
    }

    let client = CanadaPostClient::new()?;

    // Test addresses that match our formatter output
    let test_addresses = vec![
        // Standard format
        "123 Rue Principale, Montreal, QC",
        // With unit
        "1-456 Boul. Saint-Laurent, Quebec, QC",
        // With suffix
        "789A Av. Cartier, Sherbrooke, QC",
        // With unit and suffix
        "2-123B Rue Notre-Dame, Trois-Rivieres, QC",
        // With postal code
        "100 Rue Saint-Paul, Quebec, QC, G1K 3W2",
    ];

    for test_address in test_addresses {
        println!("\nTesting formatted address: {}", test_address);

        // Test both find and validate methods
        println!("  Find method:");
        let find_response = client.find_address(test_address, None, None).await?;
        let items_count = find_response
            .items
            .as_ref()
            .map(|items| items.len())
            .unwrap_or(0);
        println!("    Found {} items", items_count);

        if let Some(items) = &find_response.items {
            for (i, item) in items.iter().take(3).enumerate() {
                // Show first 3
                println!(
                    "      {}: {}",
                    i + 1,
                    item.text.as_deref().unwrap_or("No text")
                );
            }
        }

        println!("  Validate method:");
        let (is_valid, canada_post_response) = client.validate_address_string(test_address).await?;

        println!("    Valid: {}", is_valid);
        println!(
            "    Response: {}",
            canada_post_response.as_deref().unwrap_or("No response")
        );
    }

    Ok(())
}

/// Test to debug the exact API calls being made
#[tokio::test]
async fn test_debug_canada_post_api_calls() -> Result<()> {
    // Skip test if no API key is available
    let api_key = config::get_env_value("CANADA_POST_API_KEY", "");
    if api_key.is_empty() || !runs_integration_tests() {
        println!("Skipping Canada Post debug test - no API key provided");
        return Ok(());
    }

    println!("API Key available: {}", !api_key.is_empty());
    println!("API Key length: {}", api_key.len());
    println!(
        "API Key starts with: {}",
        if api_key.len() > 8 {
            &api_key[..8]
        } else {
            "too short"
        }
    );

    let client = CanadaPostClient::new()?;

    // Test with the simplest possible address
    let simple_address = "Ottawa, ON";

    println!("\nTesting simple address: {}", simple_address);

    match client.find_address(simple_address, None, None).await {
        Ok(response) => {
            println!("✅ API call successful!");
            println!(
                "Response items: {:?}",
                response.items.as_ref().map(|items| items.len())
            );

            if let Some(items) = &response.items {
                if items.is_empty() {
                    println!("⚠️  No items returned - address might be too vague or invalid");
                } else {
                    println!("✅ Got {} items", items.len());
                    for (i, item) in items.iter().take(2).enumerate() {
                        println!(
                            "  Item {}: {}",
                            i + 1,
                            item.text.as_deref().unwrap_or("No text")
                        );
                    }
                }
            } else {
                println!("⚠️  Items field is None");
            }
        }
        Err(e) => {
            println!("❌ API call failed: {}", e);
            println!("This might indicate:");
            println!("  - Invalid API key");
            println!("  - Network connectivity issues");
            println!("  - Canada Post API service issues");
            return Err(e);
        }
    }

    Ok(())
}

/// Whether the integration tests are asked for (`RUN_INTEGRATION_TESTS=true`): each request to the Canada
/// Post API is paid, so these tests do not run with the unit tests
fn runs_integration_tests() -> bool {
    std::env::var("RUN_INTEGRATION_TESTS").is_ok_and(|value| value == "true")
}
