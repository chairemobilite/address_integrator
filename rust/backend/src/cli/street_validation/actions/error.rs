use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input};

use crate::cli::street_validation::combine_data_manager::save_errored_street;

/// Process error action for a street name that needs correction at data source level
pub async fn process_error_action(
    street_name: &str,
    normalized: &str,
    municipality_code: i32,
) -> Result<()> {
    println!(
        "  {} Marking street as errored: {}",
        "❌".red(),
        street_name
    );

    // Get reason for the error
    let theme = ColorfulTheme::default();
    let reason: String = Input::with_theme(&theme)
        .with_prompt("Reason for error (optional)")
        .allow_empty(true)
        .interact_text()?;

    let reason = if reason.trim().is_empty() {
        None
    } else {
        Some(reason.trim())
    };

    // Save the errored street
    save_errored_street(street_name, normalized, municipality_code, reason).await?;

    Ok(())
}
