use anyhow::Result;
use shared::types::address_validation::UniqueAddress;
use sqlx::Row;
use std::collections::HashMap;

use super::connection::{
    get_full_aq_addresses_view, get_full_dgeq_addresses_view, get_full_oda_addresses_view,
    get_full_osm_addresses_view, get_full_pr_addresses_view,
};
use super::property_registry_matching_helpers::{
    apply_advanced_pr_matching, find_addresses_without_pr_match,
};
use crate::db::get_shared_pool;

/// Helper function to extract unit_number from database row, handling both TEXT and INTEGER types
fn extract_unit_number(row: &sqlx::postgres::PgRow) -> Result<Option<i32>, sqlx::Error> {
    // First try to get as INTEGER
    match row.try_get::<Option<i32>, _>("unit_number") {
        Ok(unit_int) => Ok(unit_int),
        Err(_) => {
            // If that fails, try to get as TEXT and parse
            match row.try_get::<Option<String>, _>("unit_number") {
                Ok(Some(unit_str)) if !unit_str.trim().is_empty() => {
                    Ok(unit_str.trim().parse::<i32>().ok())
                }
                Ok(Some(_)) => Ok(None), // Empty string
                Ok(None) => Ok(None),
                Err(e) => Err(e),
            }
        }
    }
}

/// Fetch all addresses for a specific street and municipality from all data sources
pub async fn fetch_addresses_for_street(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let mut all_addresses = HashMap::new();

    println!(
        "  Fetching addresses for normalized street: '{}'",
        normalized_street_name
    );

    // Fetch from all data sources
    let dgeq_addresses = fetch_dgeq_addresses(municipality_code, normalized_street_name).await?;
    let pr_addresses =
        fetch_property_registry_addresses(municipality_code, normalized_street_name).await?;
    let aq_addresses =
        fetch_adresses_quebec_addresses(municipality_code, normalized_street_name).await?;
    let osm_addresses = fetch_osm_addresses(municipality_code, normalized_street_name).await?;
    let oda_addresses =
        fetch_stat_can_oda_addresses(municipality_code, normalized_street_name).await?;

    println!(
        "    Addresses count: ODA: {} | DGEQ: {} | PR: {} | AQ: {} | OSM: {}",
        oda_addresses.len(),
        dgeq_addresses.len(),
        pr_addresses.len(),
        aq_addresses.len(),
        osm_addresses.len()
    );

    // Merge all addresses by unique key
    for mut addr in dgeq_addresses {
        addr.add_data_source("DGEQ");
        let key = addr.get_unique_key();
        all_addresses.entry(key).or_insert(addr);
    }

    for mut addr in pr_addresses {
        addr.add_data_source("Property Registry");
        // Set match type for exact PR matches
        addr.set_pr_match_type("exact_match");
        let key = addr.get_unique_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.add_data_source("Property Registry");
            existing.set_pr_match_type("exact_match");
            existing.merge_foreign_keys(&addr);
            // Preserve postal info from DGEQ if PR doesn't have it
        } else {
            all_addresses.insert(key, addr);
        }
    }

    // Apply sophisticated Property Registry matching for addresses without PR matches
    let addresses_without_pr = find_addresses_without_pr_match(&all_addresses);
    if !addresses_without_pr.is_empty() {
        let pr_matches = apply_advanced_pr_matching(
            addresses_without_pr,
            municipality_code,
            normalized_street_name,
        )
        .await?;

        // Merge the matched addresses back
        for (original_key, matched_addr) in pr_matches {
            if let Some(existing) = all_addresses.get_mut(&original_key) {
                existing.add_data_source("Property Registry");
                // Set the Property Registry match type
                if let Some(match_type) = matched_addr.get("match_type") {
                    existing.set_pr_match_type(match_type);

                    let display_match_type = if match_type == "match_civic_number_range" {
                        "🏠 Range Match"
                    } else if match_type == "match_without_unit" {
                        "🏠 Unit-less Match"
                    } else if match_type == "match_without_suffix" {
                        "🏠 Suffix-less Match"
                    } else {
                        "🏠 PR Match"
                    };

                    println!(
                        "    {}: {} {} ({})",
                        display_match_type,
                        existing.civic_number,
                        existing.normalized_street_name,
                        match_type
                    );
                }

                // Transfer PR foreign keys from the matched address
                if let Some(pr_address_id) = matched_addr.get("pr_address_id") {
                    if let Ok(addr_id) = pr_address_id.parse::<i32>() {
                        existing.add_pr_address_reference(addr_id);
                    }
                }
                if let Some(pr_id_provinc) = matched_addr.get("pr_id_provinc") {
                    existing.add_pr_id_provinc_reference(pr_id_provinc.clone());
                }
            }
        }
    }

    for mut addr in aq_addresses {
        addr.add_data_source("Adresses Quebec");
        let key = addr.get_unique_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.add_data_source("Adresses Quebec");
            existing.merge_foreign_keys(&addr);
        } else {
            all_addresses.insert(key, addr);
        }
    }

    for mut addr in osm_addresses {
        addr.add_data_source("OpenStreetMap");
        let key = addr.get_unique_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.add_data_source("OpenStreetMap");
            existing.merge_foreign_keys(&addr);
        } else {
            all_addresses.insert(key, addr);
        }
    }

    for mut addr in oda_addresses {
        addr.add_data_source("Statistics Canada ODA");
        let key = addr.get_unique_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.add_data_source("Statistics Canada ODA");
            existing.merge_foreign_keys(&addr);
        } else {
            all_addresses.insert(key, addr);
        }
    }

    Ok(all_addresses.into_values().collect())
}

/// Fetch DGEQ addresses for a street
async fn fetch_dgeq_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let dgeq_addresses_view = get_full_dgeq_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            postal_code,
            municipality_name_postal,
            no_sequence
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        dgeq_addresses_view
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for (_row_idx, row) in rows.iter().enumerate() {
        if let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? {
            let unit_number: Option<i32> = match extract_unit_number(&row) {
                Ok(unit) => unit,
                Err(e) => {
                    return Err(e.into());
                }
            };

            let civic_suffix: Option<String> = row.try_get("civic_number_suffix")?;
            let normalized: String = row.try_get("normalized_street_name")?;
            let postal_code: Option<String> = row.try_get("postal_code")?;
            let postal_municipality_name: Option<String> =
                row.try_get("municipality_name_postal")?;
            let dgeq_no_sequence: Option<i32> = row.try_get("no_sequence")?;

            let mut address = UniqueAddress::new_with_postal(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
                postal_code,
                postal_municipality_name,
            );

            // Set DGEQ foreign key
            address.dgeq_no_sequence = dgeq_no_sequence;

            addresses.push(address);
        }
    }

    Ok(addresses)
}

/// Fetch Property Registry addresses for a street
async fn fetch_property_registry_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let pr_addresses_view = get_full_pr_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            id,
            id_provinc
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        pr_addresses_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        if let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? {
            let unit_number: Option<i32> = extract_unit_number(&row)?;
            let civic_suffix: Option<String> = row.try_get("civic_number_suffix")?;
            let normalized: String = row.try_get("normalized_street_name")?;
            let pr_address_id: Option<i32> = row.try_get("id")?;
            let pr_id_provinc: Option<String> = row.try_get("id_provinc")?;

            let mut address = UniqueAddress::new(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
            );

            // Set Property Registry foreign keys
            if let Some(addr_id) = pr_address_id {
                address.pr_address_ids.push(addr_id);
            }
            if let Some(id_prov) = pr_id_provinc {
                address.pr_id_provincs.push(id_prov);
            }

            addresses.push(address);
        }
    }

    Ok(addresses)
}

/// Fetch Adresses Quebec addresses for a street
async fn fetch_adresses_quebec_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let aq_addresses_view = get_full_aq_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            idadr,
            idunite
        FROM {}
        WHERE address_municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        aq_addresses_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        if let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? {
            let unit_number: Option<i32> = row.try_get("unit_number")?;
            let civic_suffix: Option<String> = row.try_get("civic_number_suffix")?;
            let normalized: String = row.try_get("normalized_street_name")?;
            let idadr: Option<String> = row.try_get("idadr")?;
            let idunite: Option<String> = row.try_get("idunite")?;

            let mut address = UniqueAddress::new(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
            );

            // Set AQ foreign keys
            address.aq_idunite = idunite;
            // Add idadr to the join table collection
            if let Some(adr_id) = idadr {
                address.aq_idadrs.push(adr_id);
            }

            addresses.push(address);
        }
    }

    Ok(addresses)
}

/// Fetch OpenStreetMap addresses for a street
async fn fetch_osm_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let osm_addresses_view = get_full_osm_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            id,
            osm_id
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        osm_addresses_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        if let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? {
            let unit_number: Option<i32> = row.try_get("unit_number")?;
            let civic_suffix: Option<String> = row.try_get("civic_number_suffix")?;
            let normalized: String = row.try_get("normalized_street_name")?;
            let internal_id: Option<i32> = row.try_get("id")?;
            let osm_id: Option<String> = row.try_get("osm_id")?;

            let mut address = UniqueAddress::new(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
            );

            // Set OSM foreign keys
            if let Some(id) = internal_id {
                address.osm_internal_ids.push(id);
            }
            if let Some(osm_id_str) = osm_id {
                address.osm_ids.push(osm_id_str);
            }

            addresses.push(address);
        }
    }

    Ok(addresses)
}

/// Fetch Statistics Canada ODA addresses for a street
async fn fetch_stat_can_oda_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let oda_addresses_view = get_full_oda_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            id,
            original_id
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        oda_addresses_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(normalized_street_name)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        if let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? {
            let unit_number: Option<i32> = row.try_get("unit_number")?;
            let civic_suffix: Option<String> = row.try_get("civic_number_suffix")?;
            let normalized: String = row.try_get("normalized_street_name")?;
            let stat_can_oda_id: Option<i32> = row.try_get("id")?;
            let original_id: Option<String> = row.try_get("original_id")?;

            let mut address = UniqueAddress::new(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
            );

            // Set Statistics Canada ODA foreign keys
            address.stat_can_oda_id = stat_can_oda_id;
            address.stat_can_oda_original_id = original_id;

            addresses.push(address);
        }
    }

    Ok(addresses)
}
