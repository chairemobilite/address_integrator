//! Synchronization of the combined streets with the current OpenStreetMap data

use anyhow::Result;
use dialoguer::{theme::ColorfulTheme, Confirm};
use std::collections::{HashMap, HashSet};

use crate::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;

/// Update osm_name columns in combined_streets based on current OSM data
/// This function:
/// 1. Sets osm_name for combined_streets that match OSM data but don't have it set
/// 2. Clears osm_name for combined_streets that no longer exist in OSM data
/// 3. Updates is_in_osm flag accordingly
pub async fn update_osm_names_in_combined_streets(
    municipality_code: i32,
) -> Result<(usize, usize)> {
    let pool = get_shared_pool(None).await;
    let combined_table = get_full_combined_streets_table();

    // Get current OSM street data for this municipality
    let osm_streets = crate::db::openstreetmap::queries::fetch_streets_by_municipality_code(
        municipality_code,
        false,
    )
    .await?;

    if osm_streets.is_empty() {
        return Ok((0, 0));
    }

    // Create a map of normalized -> street_name for OSM data
    let mut osm_normalized_to_name: HashMap<String, String> = HashMap::new();
    for osm_street in &osm_streets {
        let parsed_street =
            crate::utils::street_names::parse_street(&osm_street.street_name, municipality_code)?;
        osm_normalized_to_name.insert(parsed_street.normalized, osm_street.street_name.clone());
    }

    // 1. Update combined_streets that should have osm_name set
    let update_query = format!(
        r#"
        UPDATE {} 
        SET 
            osm_name = $2,
            is_in_osm = true
        WHERE 
            municipality_code = $1 
            AND normalized = $3
            AND (osm_name IS NULL OR osm_name != $2 OR is_in_osm = false)
        "#,
        combined_table
    );

    let mut updated_count = 0;
    for (normalized, osm_name) in &osm_normalized_to_name {
        let rows_affected = sqlx::query(&update_query)
            .bind(municipality_code)
            .bind(osm_name)
            .bind(normalized)
            .execute(&pool)
            .await?
            .rows_affected();

        updated_count += rows_affected as usize;
    }

    // 2. Clear osm_name for streets that no longer exist in OSM
    // Only do this if we have OSM data (to avoid clearing due to import errors)
    let cleared_count = if !osm_normalized_to_name.is_empty() {
        let placeholders: Vec<String> = (0..osm_normalized_to_name.len())
            .map(|i| format!("${}", i + 2))
            .collect();

        let clear_query = format!(
            r#"
            UPDATE {} 
            SET 
                osm_name = NULL,
                is_in_osm = false
            WHERE 
                municipality_code = $1 
                AND osm_name IS NOT NULL
                AND normalized NOT IN ({})
            "#,
            combined_table,
            placeholders.join(", ")
        );

        let mut query_builder = sqlx::query(&clear_query).bind(municipality_code);
        for normalized in osm_normalized_to_name.keys() {
            query_builder = query_builder.bind(normalized);
        }

        query_builder.execute(&pool).await?.rows_affected() as usize
    } else {
        0
    };

    // Step 3: Update validation records to set related_to_osm = true
    // for ALL streets that have is_in_osm = true but validation records don't reflect this
    let validations_table = get_full_combined_street_validations_table();
    let update_validations_query = format!(
        r#"
        UPDATE {} cv
        SET 
            related_to_osm = true
        FROM {} cs
        WHERE 
            cv.combined_street_id = cs.id
            AND cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cv.related_to_osm = false
        "#,
        validations_table, combined_table
    );

    let validations_updated = sqlx::query(&update_validations_query)
        .bind(municipality_code)
        .execute(&pool)
        .await?
        .rows_affected() as usize;

    if validations_updated > 0 {
        println!(
            "   Updated {} validation record(s) to reflect OSM presence",
            validations_updated
        );
    }

    Ok((updated_count, cleared_count))
}

/// Clean up obsolete validation actions for OSM-only streets that no longer exist
/// This function identifies combined_streets records that:
/// 1. Only exist in OSM (not in other sources)  
/// 2. Have validation actions (ignored, errored, etc.)
/// 3. No longer exist in current OSM data
///
/// And removes them to prevent cluttering the validation interface
pub async fn cleanup_obsolete_osm_validations(municipality_code: i32) -> Result<usize> {
    let pool = get_shared_pool(None).await;
    let combined_table = get_full_combined_streets_table();

    // Get current OSM street data for this municipality
    let osm_streets = crate::db::openstreetmap::queries::fetch_streets_by_municipality_code(
        municipality_code,
        false,
    )
    .await?;

    // Create a set of normalized names that currently exist in OSM
    let mut current_osm_normalized: HashSet<String> = HashSet::new();
    for osm_street in &osm_streets {
        let parsed_street =
            crate::utils::street_names::parse_street(&osm_street.street_name, municipality_code)?;
        current_osm_normalized.insert(parsed_street.normalized);
    }

    let validations_table = get_full_combined_street_validations_table();

    // Create normalized names list for SQL query
    let osm_normalized_list: Vec<String> = current_osm_normalized.into_iter().collect();

    // Only proceed if we have current OSM data to compare against
    if osm_normalized_list.is_empty() {
        println!(
            "   No current OSM data found for municipality {}",
            municipality_code
        );
        return Ok(0);
    }

    println!("   Found {} current OSM streets", osm_normalized_list.len());

    // Create placeholders for the normalized names
    let placeholders: Vec<String> = (0..osm_normalized_list.len())
        .map(|i| format!("${}", i + 2))
        .collect();

    // Find normalized names that will be deleted (those not in current OSM data)
    let current_osm_set: HashSet<String> = osm_normalized_list.iter().cloned().collect();

    // Get all normalized names from combined_streets that could be affected
    let all_combined_query = format!(
        r#"
        SELECT DISTINCT normalized
        FROM {} cs
        WHERE cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cs.is_in_dgeq = false
            AND cs.is_in_pr = false
            AND cs.is_in_rqa = false
            AND cs.is_in_qo = false
            AND cs.is_in_oda = false
        ORDER BY normalized
        "#,
        combined_table
    );

    let all_normalized: Vec<String> = sqlx::query_scalar(&all_combined_query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    println!(
        "   Found {} OSM-only combined_streets records",
        all_normalized.len()
    );

    // Find which ones will be deleted (not in current OSM)
    let to_delete: Vec<String> = all_normalized
        .into_iter()
        .filter(|normalized| !current_osm_set.contains(normalized))
        .collect();

    println!(
        "   {} streets would be deleted (not in current OSM)",
        to_delete.len()
    );

    // Also check for obsolete validation actions
    let obsolete_validations_query = format!(
        r#"
        SELECT csv.id, csv.old_normalized, csv.action
        FROM {} csv
        WHERE csv.municipality_code = $1
            AND csv.related_to_osm = true
            AND csv.related_to_dgeq = false
            AND csv.related_to_pr = false
            AND csv.related_to_rqa = false
            AND csv.related_to_rqrr = false
            AND csv.related_to_qo = false
            AND csv.related_to_oda = false
            AND csv.old_normalized IS NOT NULL
        ORDER BY csv.old_normalized
        "#,
        validations_table
    );

    let obsolete_validations: Vec<(i32, String, String)> =
        sqlx::query_as(&obsolete_validations_query)
            .bind(municipality_code)
            .fetch_all(&pool)
            .await?;

    let obsolete_validation_ids: Vec<i32> = obsolete_validations
        .iter()
        .filter(|(_, old_normalized, _)| !current_osm_set.contains(old_normalized))
        .map(|(id, _, _)| *id)
        .collect();

    println!(
        "   Found {} obsolete validation actions (original street names no longer in OSM)",
        obsolete_validation_ids.len()
    );

    if !obsolete_validation_ids.is_empty() {
        println!("   Obsolete validation actions:");
        for (id, old_normalized, action) in &obsolete_validations {
            if !current_osm_set.contains(old_normalized) {
                println!(
                    "     - ID {}: {} '{}' (no longer in OSM)",
                    id, action, old_normalized
                );
            }
        }
    }

    if to_delete.is_empty() && obsolete_validation_ids.is_empty() {
        println!("   All OSM-only combined_streets still exist in current OSM data");
        return Ok(0);
    }

    // Show user what will be deleted
    println!(
        "   Will delete {} obsolete OSM validation(s):",
        to_delete.len()
    );
    for normalized in &to_delete {
        println!("     • {}", normalized);
    }
    println!();

    // Ask for confirmation
    let theme = ColorfulTheme::default();
    let confirmed = Confirm::with_theme(&theme)
        .with_prompt("Delete these obsolete validation records?")
        .default(false)
        .interact()?;

    if !confirmed {
        println!("   Cleanup cancelled by user");
        return Ok(0);
    }

    // Execute both deletes in a single transaction for consistency
    let mut transaction = pool.begin().await?;

    // First delete obsolete validation records for OSM-only streets that no longer exist
    let delete_validations_query = format!(
        r#"
        DELETE FROM {} cv
        WHERE cv.municipality_code = $1
            AND cv.related_to_osm = true
            AND cv.related_to_dgeq = false
            AND cv.related_to_pr = false
            AND cv.related_to_rqa = false
            AND cv.related_to_rqrr = false
            AND cv.related_to_qo = false
            AND cv.related_to_oda = false
            AND cv.old_normalized NOT IN ({})
        "#,
        validations_table,
        placeholders.join(", ")
    );

    let mut validation_query = sqlx::query(&delete_validations_query).bind(municipality_code);
    for normalized in &osm_normalized_list {
        validation_query = validation_query.bind(normalized);
    }

    let validations_deleted = validation_query
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Then delete obsolete combined_streets records for OSM-only streets that no longer exist
    let delete_combined_query = format!(
        r#"
        DELETE FROM {} cs
        WHERE cs.municipality_code = $1
            AND cs.is_in_osm = true
            AND cs.is_in_dgeq = false
            AND cs.is_in_pr = false
            AND cs.is_in_rqa = false
            AND cs.is_in_qo = false
            AND cs.is_in_oda = false
            AND cs.normalized NOT IN ({})
        "#,
        combined_table,
        placeholders.join(", ")
    );

    let mut combined_query = sqlx::query(&delete_combined_query).bind(municipality_code);
    for normalized in &osm_normalized_list {
        combined_query = combined_query.bind(normalized);
    }

    let combined_deleted = combined_query
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Commit the transaction
    transaction.commit().await?;

    let deleted_count = combined_deleted as usize;

    if deleted_count > 0 || validations_deleted > 0 {
        println!(
            "   Cleaned up {} obsolete OSM street(s), {} related validation records",
            deleted_count, validations_deleted
        );
    }

    Ok(deleted_count)
}
