use anyhow::{anyhow, Context, Result};
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input, Select};

use crate::db::quebec_municipalities::queries::{
    get_municipality_by_code, search_municipalities, Municipality,
};
use crate::utils::municipality::{is_municipality_code, parse_municipality_code};

/// Get municipality input from user with autocomplete
pub async fn get_municipality_input() -> Result<Municipality> {
    let theme = ColorfulTheme::default();

    let user_input: String = Input::with_theme(&theme)
        .with_prompt("Enter municipality code (1-5 digits) or municipality name")
        .interact_text()?;

    let trimmed_input = user_input.trim();

    if is_municipality_code(trimmed_input) {
        match get_municipality_by_code(parse_municipality_code(trimmed_input)?).await? {
            Some(municipality) => {
                println!(
                    "{} Found municipality: {} ({})",
                    "✅".green(),
                    municipality.name.cyan(),
                    municipality.code_int.unwrap_or(0).to_string().yellow()
                );
                Ok(municipality)
            }
            None => Err(anyhow!(
                "No municipality found with code: {}",
                trimmed_input
            )),
        }
    } else {
        let search_results = search_municipalities(trimmed_input, 10).await?;

        if search_results.is_empty() {
            return Err(anyhow!(
                "No municipalities found matching: {}",
                trimmed_input
            ));
        }

        if search_results.len() == 1 {
            let municipality = search_results.into_iter().next().unwrap();
            println!(
                "{} Found municipality: {} ({})",
                "✅".green(),
                municipality.name.cyan(),
                municipality.code_int.unwrap_or(0).to_string().yellow()
            );
            Ok(municipality)
        } else {
            let display_names: Vec<String> =
                search_results.iter().map(|m| m.display_name()).collect();

            let selection = Select::with_theme(&theme)
                .with_prompt("Select a municipality")
                .items(&display_names)
                .interact()?;

            Ok(search_results[selection].clone())
        }
    }
}

/// Get municipality by code directly
pub async fn get_municipality_by_code_input(code: i32) -> Result<Municipality> {
    match get_municipality_by_code(code).await? {
        Some(municipality) => Ok(municipality),
        None => Err(anyhow!("No municipality found with code: {}", code)),
    }
}

/// Municipality of `municipality_code`, or asked to the user when `None`
pub async fn select_municipality(municipality_code: Option<i32>) -> Result<Municipality> {
    let Some(code) = municipality_code else {
        return get_municipality_input().await;
    };
    let municipality = get_municipality_by_code_input(code)
        .await
        .with_context(|| format!("Invalid municipality code {code}"))?;
    println!(
        "✅ Using municipality: {} ({})",
        municipality.name.green(),
        code.to_string().yellow()
    );
    Ok(municipality)
}

#[cfg(test)]
mod tests {
    use crate::db::quebec_municipalities::queries::Municipality;
    use crate::utils::municipality::{is_municipality_code, parse_municipality_code};

    #[tokio::test]
    async fn test_is_municipality_code() {
        // Valid codes
        assert!(is_municipality_code("12345"));
        assert!(is_municipality_code("1234"));
        assert!(is_municipality_code("123"));
        assert!(is_municipality_code("12"));
        assert!(is_municipality_code("1"));
        assert!(is_municipality_code("00001"));
        assert!(is_municipality_code("00012"));
        assert!(is_municipality_code("00123"));
        assert!(is_municipality_code("01234"));
        assert!(is_municipality_code("12345"));

        // Invalid codes
        assert!(!is_municipality_code("00000")); // Zero is not a valid code
        assert!(!is_municipality_code("-123")); // Negative number
        assert!(!is_municipality_code("123456")); // Too long
        assert!(!is_municipality_code("")); // Empty
        assert!(!is_municipality_code("abc")); // Not numeric
        assert!(!is_municipality_code("12a34")); // Mixed
    }

    #[tokio::test]
    async fn test_parse_municipality_code() {
        // Valid codes
        assert_eq!(parse_municipality_code("12345").unwrap(), 12345);
        assert_eq!(parse_municipality_code("1234").unwrap(), 1234);
        assert_eq!(parse_municipality_code("123").unwrap(), 123);
        assert_eq!(parse_municipality_code("12").unwrap(), 12);
        assert_eq!(parse_municipality_code("1").unwrap(), 1);
        assert_eq!(parse_municipality_code("01234").unwrap(), 1234);
        assert_eq!(parse_municipality_code("00123").unwrap(), 123);
        assert_eq!(parse_municipality_code("00012").unwrap(), 12);
        assert_eq!(parse_municipality_code("00001").unwrap(), 1);

        // Invalid codes
        assert!(parse_municipality_code("0").is_err());
        assert!(parse_municipality_code("00000").is_err());
        assert!(parse_municipality_code("-123").is_err());
        assert!(parse_municipality_code("123456").is_err()); // Too long
        assert!(parse_municipality_code("").is_err()); // Empty
        assert!(parse_municipality_code("abc").is_err()); // Not numeric
        assert!(parse_municipality_code("12a34").is_err()); // Mixed
    }

    #[tokio::test]
    async fn test_municipality_display_name() {
        let municipality = Municipality {
            id: 1,
            code_int: Some(12345),
            name: "Test Municipality".to_string(),
        };

        assert_eq!(municipality.display_name(), "Test Municipality (12345)");

        let municipality_no_code = Municipality {
            id: 2,
            code_int: None,
            name: "No Code Municipality".to_string(),
        };

        assert_eq!(
            municipality_no_code.display_name(),
            "No Code Municipality (0)"
        );
    }
}
