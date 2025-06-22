use anyhow::Result;

/// Process "validate_later" action for a street
/// This action simply skips the current street and moves to the next one
/// without creating any database records or validation actions
pub async fn process_validate_later_action(
    street_name: &str,
    _normalized_name: &str,
    _sources: &Vec<String>,
    _municipality_code: i32,
) -> Result<()> {
    println!(
        "  Added '{}' to investigate/validate later list - skipping for now",
        street_name
    );

    // This action intentionally does nothing except provide user feedback
    // The street will be processed again in future runs

    Ok(())
}
