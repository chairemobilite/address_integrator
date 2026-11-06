//! First address-validator slice: RQA unitless uniques on kept streets,
//! exact PR match (civic + suffix, no postal) only when the PR geog is
//! entrance-aligned. DGEQ, OSM, and ODA are shown but not required to save.

use anyhow::Result;
use colored::*;
use shared::config;
use shared::types::address_validation::{
    save_criteria_label, AddressValidationResult, StreetValidationSummary, UniqueAddress,
    PR_RQA_AUTO_SAVE_MAX_DISTANCE_M,
};
use shared::types::combined_addresses::needs_geog_update;
use shared::types::combined_streets::CombinedStreet;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use super::helpers::validate_single_address;
use crate::db::combined::address_queries;
use crate::db::combined::combined_addresses_queries::{self, GeogUpdate};
use crate::utils::canada_post::CanadaPostClient;

/// Match RQA unitless addresses for one kept street and auto-save the required-source hits.
pub async fn process_street_rqa_first(
    street: &CombinedStreet,
    canada_post_client: Option<&CanadaPostClient>,
    municipality_name: &str,
    existing_high_quality_addresses: Option<&HashSet<String>>,
    street_index: usize,
    total_streets: usize,
    pause_after_street: bool,
) -> Result<(StreetValidationSummary, Vec<AddressValidationResult>)> {
    let require_canada_post = canada_post_client.is_some();
    let addresses = address_queries::fetch_rqa_first_unitless_addresses_for_street(
        street.municipality_code.unwrap_or(0),
        &street.normalized,
    )
    .await?;

    let street_id = street.id.unwrap_or(0);
    let existing_by_key: HashMap<String, _> = if let Some(id) = street.id {
        combined_addresses_queries::get_existing_combined_addresses_for_street(
            street.municipality_code.unwrap_or(0),
            id,
        )
        .await?
        .into_iter()
        .map(|row| (row.get_unique_key(), row))
        .collect()
    } else {
        HashMap::new()
    };

    let already_saved: HashSet<String> = addresses
        .iter()
        .filter(|addr| {
            let key = combined_addresses_queries::existing_combined_key(addr, street_id);
            existing_by_key.contains_key(&key)
                || existing_high_quality_addresses.is_some_and(|keys| keys.contains(&key))
        })
        .map(|addr| addr.civic_match_key())
        .collect();

    let geog_refresh: HashMap<String, GeogUpdate> = addresses
        .iter()
        .filter_map(|addr| {
            let existing = existing_by_key.get(
                &combined_addresses_queries::existing_combined_key(addr, street_id),
            )?;
            let wkt = addr.pr_geog_wkt()?;
            needs_geog_update(
                existing.latitude,
                existing.longitude,
                addr.pr_latitude,
                addr.pr_longitude,
            )
            .then(|| {
                let update = GeogUpdate {
                    id: existing.id,
                    wkt,
                    entrance_aligned: addr.pr_geog_changed_entrance_aligned,
                };
                (addr.civic_match_key(), update)
            })
        })
        .collect();

    let mut street_summary = StreetValidationSummary::new(
        street
            .corrected
            .clone()
            .unwrap_or_else(|| "Unknown".to_string()),
        street.normalized.clone(),
        street.municipality_code.unwrap_or(0),
    );

    display_rqa_unique_matches(
        street,
        &addresses,
        &already_saved,
        &geog_refresh,
        street_index,
        total_streets,
        require_canada_post,
    );

    let accepted_far = confirm_far_pr_matches(&addresses, &already_saved, require_canada_post)?;

    if pause_after_street {
        print!("   Press Enter for the next street...");
        io::stdout().flush()?;
        let mut buf = String::new();
        io::stdin().read_line(&mut buf)?;
    }

    let candidates: Vec<UniqueAddress> = addresses
        .into_iter()
        .filter(|addr| {
            if already_saved.contains(&addr.civic_match_key()) {
                false
            } else if addr.can_auto_save(require_canada_post, false) {
                true
            } else if addr.needs_save_confirmation(require_canada_post, false) {
                accepted_far.contains(&addr.civic_match_key())
            } else {
                false
            }
        })
        .collect();

    let mut validation_results = Vec::new();
    if let Some(canada_post_client) = canada_post_client {
        for address in &candidates {
            let result =
                validate_single_address(address, street, canada_post_client, municipality_name)
                    .await?;
            street_summary.add_result(&result);
            validation_results.push(result);
        }
    } else {
        for address in candidates {
            let result = AddressValidationResult::new(address, false, None, String::new());
            street_summary.add_result(&result);
            validation_results.push(result);
        }
    }

    let to_save: Vec<AddressValidationResult> = validation_results
        .into_iter()
        .filter(|result| {
            result
                .address
                .meets_save_criteria(require_canada_post, result.is_valid_in_canada_post)
        })
        .collect();

    if !to_save.is_empty() {
        match combined_addresses_queries::save_validated_addresses(
            street,
            &to_save,
            require_canada_post,
        )
        .await
        {
            Ok(saved_count) => {
                if saved_count > 0 {
                    println!(
                        "    ✅ Saved {} address(es) ({})",
                        saved_count,
                        save_criteria_label(require_canada_post)
                    );
                }
            }
            Err(e) => {
                println!(
                    "    ⚠️  Failed to save addresses (transaction rolled back): {}",
                    e
                );
            }
        }
    }

    let geog_updates: Vec<GeogUpdate> = geog_refresh.into_values().collect();
    if !geog_updates.is_empty() {
        match combined_addresses_queries::update_combined_address_geogs(&geog_updates).await {
            Ok(updated) => {
                if updated > 0 {
                    println!(
                        "    ✅ Updated geog on {} already-saved address(es)",
                        updated
                    );
                }
            }
            Err(e) => {
                println!("    ⚠️  Failed to update geog: {}", e);
            }
        }
    }

    Ok((street_summary, to_save))
}

fn source_mark(address: &UniqueAddress, source: &str) -> String {
    if address.data_sources.contains(source) {
        "✓".green().to_string()
    } else {
        "-".dimmed().to_string()
    }
}

fn format_distance(distance_m: Option<i32>) -> String {
    match distance_m {
        Some(m) if m <= 25 => format!("{m} m").green().to_string(),
        Some(m) if m <= PR_RQA_AUTO_SAVE_MAX_DISTANCE_M => format!("{m} m").yellow().to_string(),
        Some(m) => format!("{m} m").red().to_string(),
        None => "-".dimmed().to_string(),
    }
}

fn display_rqa_unique_matches(
    street: &CombinedStreet,
    addresses: &[UniqueAddress],
    already_saved: &HashSet<String>,
    geog_refresh: &HashMap<String, GeogUpdate>,
    street_index: usize,
    total_streets: usize,
    require_canada_post: bool,
) {
    let street_name = street.corrected.as_deref().unwrap_or("Unknown");
    let pr_count = addresses.iter().filter(|a| a.has_exact_pr_match()).count();
    let dgeq_count = addresses
        .iter()
        .filter(|a| a.data_sources.contains("DGEQ"))
        .count();
    let osm_count = addresses
        .iter()
        .filter(|a| a.data_sources.contains("OpenStreetMap"))
        .count();
    let auto_saveable = addresses
        .iter()
        .filter(|a| {
            !already_saved.contains(&a.civic_match_key())
                && a.can_auto_save(require_canada_post, false)
        })
        .count();
    let confirmable = addresses
        .iter()
        .filter(|a| {
            !already_saved.contains(&a.civic_match_key())
                && a.needs_save_confirmation(require_canada_post, false)
        })
        .count();

    println!();
    println!(
        "🏠 [{}/{}] {}",
        street_index,
        total_streets,
        street_name.bold()
    );
    println!(
        "   normalized: {} | rqa_name: {}",
        street.normalized.cyan(),
        street.rqa_name.as_deref().unwrap_or("-").yellow()
    );
    println!(
        "   RQA unique: {} | PR {} | DGEQ {} | OSM {} | auto-save {} | confirm >{}m {} | already saved {} | geog upd {}",
        addresses.len().to_string().cyan(),
        pr_count.to_string().green(),
        dgeq_count.to_string().green(),
        osm_count.to_string().green(),
        auto_saveable.to_string().yellow(),
        PR_RQA_AUTO_SAVE_MAX_DISTANCE_M,
        confirmable.to_string().red(),
        already_saved.len().to_string().bright_cyan(),
        geog_refresh.len().to_string().yellow()
    );

    if addresses.is_empty() {
        println!("   No unitless RQA addresses for this street.");
        return;
    }

    println!(
        "   {:<8} {:<8} {:<10} {:<4} {:<5} {:<4} {:<4} {:<6} {:<10} {}",
        "Civic".bold(),
        "Suffix".bold(),
        "Postal".bold(),
        "PR".bold(),
        "DGEQ".bold(),
        "OSM".bold(),
        "ODA".bold(),
        "Align".bold(),
        "PR↔RQA".bold(),
        "Save".bold()
    );

    for address in addresses {
        let suffix = address.civic_number_suffix.as_deref().unwrap_or("-");
        let postal = address.postal_code.as_deref().unwrap_or("-");
        let save = if geog_refresh.contains_key(&address.civic_match_key()) {
            "upd".yellow().to_string()
        } else if already_saved.contains(&address.civic_match_key()) {
            "saved".bright_cyan().to_string()
        } else if address.can_auto_save(require_canada_post, false) {
            "yes".green().to_string()
        } else if address.needs_save_confirmation(require_canada_post, false) {
            "ask".yellow().to_string()
        } else {
            "-".dimmed().to_string()
        };

        println!(
            "   {:<8} {:<8} {:<10} {:<4} {:<5} {:<4} {:<4} {:<6} {:<10} {}",
            address.civic_number.to_string().cyan(),
            suffix,
            postal,
            source_mark(address, "Property Registry"),
            source_mark(address, "DGEQ"),
            source_mark(address, "OpenStreetMap"),
            source_mark(address, "Statistics Canada ODA"),
            format_aligned(address.pr_geog_changed_entrance_aligned),
            format_distance(address.pr_rqa_distance_m),
            save
        );
    }
}

fn format_aligned(aligned: Option<bool>) -> String {
    match aligned {
        Some(true) => "✓".green().to_string(),
        Some(false) => "✗".red().to_string(),
        None => "-".dimmed().to_string(),
    }
}

fn confirm_far_pr_matches(
    addresses: &[UniqueAddress],
    already_saved: &HashSet<String>,
    require_canada_post: bool,
) -> Result<HashSet<String>> {
    let mut accepted = HashSet::new();
    let far: Vec<&UniqueAddress> = addresses
        .iter()
        .filter(|addr| {
            !already_saved.contains(&addr.civic_match_key())
                && addr.needs_save_confirmation(require_canada_post, false)
        })
        .collect();

    if far.is_empty() {
        return Ok(accepted);
    }

    println!(
        "   {} {} match(es) farther than {} m — type y or n for each:",
        "⚠️".yellow(),
        far.len(),
        PR_RQA_AUTO_SAVE_MAX_DISTANCE_M
    );

    for address in far {
        let suffix = address.civic_number_suffix.as_deref().unwrap_or("");
        let distance = address
            .pr_rqa_distance_m
            .map(|m| format!("{m} m"))
            .unwrap_or_else(|| "unknown".to_string());

        println!(
            "   {} {}{}  PR↔RQA {}",
            address.civic_number.to_string().cyan(),
            suffix,
            if suffix.is_empty() { "" } else { " " },
            distance.red()
        );

        if let (Some(lat), Some(lon)) = (address.pr_latitude, address.pr_longitude) {
            println!(
                "   OSM editor (PR): {}",
                osm_editor_url(lat, lon).yellow().bold().underline()
            );
        } else {
            println!("   {} No PR coordinates for OSM editor link", "⚠️".yellow());
        }

        if read_yes_no("   Save this PR match? [y/n]: ")? {
            accepted.insert(address.civic_match_key());
        }
    }

    Ok(accepted)
}

fn read_yes_no(prompt: &str) -> Result<bool> {
    loop {
        print!("{prompt}");
        io::stdout().flush()?;
        let mut buf = String::new();
        io::stdin().read_line(&mut buf)?;
        match parse_yes_no(&buf) {
            Some(answer) => return Ok(answer),
            None => println!("   Type y or n."),
        }
    }
}

fn parse_yes_no(input: &str) -> Option<bool> {
    match input.trim().to_ascii_lowercase().as_str() {
        "y" => Some(true),
        "n" => Some(false),
        _ => None,
    }
}

fn osm_editor_url(lat: f64, lon: f64) -> String {
    let base = config::get_env_value(
        "EDIT_OSM_IN_ID_EDITOR_URL",
        "https://www.openstreetmap.org/edit",
    );
    format!("{}#map=20/{}/{}", base.trim_end_matches('/'), lat, lon)
}

#[cfg(test)]
mod tests {
    use super::parse_yes_no;

    #[test]
    fn parse_yes_no_accepts_only_y_or_n() {
        let cases = [
            ("y", Some(true)),
            ("Y", Some(true)),
            (" n\n", Some(false)),
            ("N", Some(false)),
            ("", None),
            ("\n", None),
            ("yes", None),
            ("no", None),
            (" ", None),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_yes_no(input), expected, "input={input:?}");
        }
    }
}
