use anyhow::Result;
use colored::*;
use dialoguer::{theme::ColorfulTheme, Input};

use crate::cli::street_validation::combine_data_manager::save_errored_street;
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};

/// Process error action for a street name that needs correction at data source level
pub async fn process_error_action(
    street_name: &str,
    normalized: &str,
    sources: &Vec<String>,
    municipality_code: i32,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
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

    // Collect source information
    let (pr_name, osm_name, aq_name, stat_can_name, quebec_odonym_name, dgeq_no, sources_flags) =
        collect_source_info(
            normalized,
            sources,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
        );

    // Save the errored street
    save_errored_street(
        street_name,
        normalized,
        municipality_code,
        None, // borough_code
        reason,
        pr_name.as_deref(),
        osm_name.as_deref(),
        aq_name.as_deref(),
        stat_can_name.as_deref(),
        quebec_odonym_name.as_deref(),
        dgeq_no,
        sources_flags,
    )
    .await?;

    Ok(())
}

/// Collect source information for the errored street
fn collect_source_info(
    normalized: &str,
    sources: &Vec<String>,
    all_streets_by_data_source: &AllStreetsByDataSource,
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
) -> (
    Option<String>,                       // property_registry_name
    Option<String>,                       // openstreetmap_name
    Option<String>,                       // aq_name
    Option<String>,                       // stat_can_name
    Option<String>,                       // quebec_odonym_name
    Option<i32>,                          // dgeq_no
    (bool, bool, bool, bool, bool, bool), // source flags
) {
    let mut pr_name = None;
    let mut osm_name = None;
    let mut aq_name = None;
    let mut stat_can_name = None;
    let mut quebec_odonym_name = None;
    let mut dgeq_no = None;

    // Determine which sources have this street
    let has_pr = sources.contains(&"Property Registry".to_string());
    let has_qo = sources.contains(&"Quebec Odonyms".to_string());
    let has_osm = sources.contains(&"OpenStreetMap".to_string());
    let has_oda = sources.contains(&"Statistics Canada ODA".to_string());
    let has_dgeq = sources.contains(&"DGEQ".to_string());
    let has_aq = sources.contains(&"AQ Geo Routes".to_string());

    // Collect Property Registry name
    if has_pr {
        if let Some(data_source) = all_parsed_streets_by_data_source.get("Property Registry") {
            if let Some(parsed_street) = data_source.get(normalized) {
                pr_name = Some(parsed_street.original.clone());
            }
        }
    }

    // Collect OpenStreetMap name
    if has_osm {
        if let Some(data_source) = all_parsed_streets_by_data_source.get("OpenStreetMap") {
            if let Some(parsed_street) = data_source.get(normalized) {
                osm_name = Some(parsed_street.original.clone());
            }
        }
    }

    // Collect Adresses Quebec name
    if has_aq {
        if let Some(data_source) = all_parsed_streets_by_data_source.get("AQ Geo Routes") {
            if let Some(parsed_street) = data_source.get(normalized) {
                aq_name = Some(parsed_street.original.clone());
            }
        }
    }

    // Collect Statistics Canada ODA name
    if has_oda {
        if let Some(data_source) = all_parsed_streets_by_data_source.get("Statistics Canada ODA") {
            if let Some(parsed_street) = data_source.get(normalized) {
                stat_can_name = Some(parsed_street.original.clone());
            }
        }
    }

    // Collect Quebec Odonym name
    if has_qo {
        if let Some(data_source) = all_parsed_streets_by_data_source.get("Quebec Odonyms") {
            if let Some(parsed_street) = data_source.get(normalized) {
                quebec_odonym_name = Some(parsed_street.original.clone());
            }
        }
    }

    // Collect DGEQ name and sequence number
    if has_dgeq {
        if let Some(data_source_street) = all_streets_by_data_source.dgeq.get(normalized) {
            dgeq_no = Some(data_source_street.dgeq_odonym_no_sequence);
        }
    }

    (
        pr_name,
        osm_name,
        aq_name,
        stat_can_name,
        quebec_odonym_name,
        dgeq_no,
        (has_pr, has_qo, has_osm, has_oda, has_dgeq, has_aq),
    )
}
