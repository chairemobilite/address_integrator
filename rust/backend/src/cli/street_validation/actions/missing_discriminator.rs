use anyhow::Result;
use colored::*;

use crate::cli::street_validation::combine_data_manager::save_missing_discriminator_street;

/// Process "missing discriminator" action for a street
pub async fn process_missing_discriminator_action(
    street_name: &str,
    normalized: &str,
    municipality_code: i32,
) -> Result<()> {
    println!("  Marking street as needing discriminator: {}", street_name);

    // Save the street with "missing discriminator" status
    if let Err(e) =
        save_missing_discriminator_street(street_name, normalized, municipality_code).await
    {
        println!(
            "  {} Error saving missing discriminator street: {}",
            "❌".red(),
            e.to_string().red()
        );
    } else {
        println!(
            "  {} Street added to missing discriminator list successfully",
            "✓".green()
        );
    }

    Ok(())
}
