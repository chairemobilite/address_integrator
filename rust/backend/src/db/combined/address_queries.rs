use anyhow::Result;
use shared::types::address_validation::UniqueAddress;
use sqlx::Row;
use std::collections::HashMap;

use super::connection::{
    get_full_dgeq_addresses_view, get_full_oda_addresses_view, get_full_osm_addresses_view,
    get_full_pr_addresses_view, get_full_rqa_addresses_view,
};
use super::property_registry_matching_helpers::{
    apply_advanced_pr_matching, find_addresses_without_pr_match,
};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::rqa::connection::get_full_table_name as get_full_rqa_addresses_table;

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

#[allow(dead_code)]
fn index_by_unique_key(addresses: Vec<UniqueAddress>) -> HashMap<String, UniqueAddress> {
    let mut map: HashMap<String, UniqueAddress> = HashMap::new();
    for addr in addresses {
        let key = addr.get_unique_key();
        if let Some(existing) = map.get_mut(&key) {
            existing.merge_foreign_keys(&addr);
            existing.merge_postal_info(&addr, false);
        } else {
            map.insert(key, addr);
        }
    }
    map
}

/// Unitless civic+suffix index. Postal is never part of the key (PR has none).
fn index_unitless_by_civic(addresses: Vec<UniqueAddress>) -> HashMap<String, UniqueAddress> {
    let mut map: HashMap<String, UniqueAddress> = HashMap::new();
    for addr in addresses {
        if !addr.is_unitless() {
            continue;
        }
        let key = addr.civic_match_key();
        if let Some(existing) = map.get_mut(&key) {
            existing.merge_foreign_keys(&addr);
            existing.merge_pr_geog(&addr);
        } else {
            map.insert(key, addr);
        }
    }
    map
}

fn optional_f64(row: &sqlx::postgres::PgRow, column: &str) -> Option<f64> {
    row.try_get::<Option<f64>, _>(column).ok().flatten()
}

fn optional_bool(row: &sqlx::postgres::PgRow, column: &str) -> Option<bool> {
    row.try_get::<Option<bool>, _>(column).ok().flatten()
}

/// RQA-first unique addresses for a kept street: unitless RQA rows, then exact
/// civic/suffix matches from the other sources. Units and fuzzy PR matching are skipped.
pub async fn fetch_rqa_first_unitless_addresses_for_street(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    println!(
        "  Fetching RQA-first addresses for normalized street: '{}'",
        normalized_street_name
    );

    let rqa_addresses = fetch_rqa_addresses(municipality_code, normalized_street_name).await?;
    let pr_by_key = index_unitless_by_civic(
        fetch_property_registry_addresses(municipality_code, normalized_street_name).await?,
    );
    let dgeq_by_key = index_unitless_by_civic(
        fetch_dgeq_addresses(municipality_code, normalized_street_name).await?,
    );
    let osm_by_key = index_unitless_by_civic(
        fetch_osm_addresses(municipality_code, normalized_street_name).await?,
    );
    let oda_by_key = index_unitless_by_civic(
        fetch_stat_can_oda_addresses(municipality_code, normalized_street_name).await?,
    );

    let rqa_with_unit = rqa_addresses
        .iter()
        .filter(|addr| !addr.is_unitless())
        .count();

    let mut all_addresses: HashMap<String, UniqueAddress> = HashMap::new();
    for mut addr in rqa_addresses {
        if !addr.is_unitless() {
            continue;
        }

        addr.add_data_source("RQA");
        let key = addr.civic_match_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.merge_foreign_keys(&addr);
            existing.merge_postal_info(&addr, true);
            continue;
        }

        // PR match is civic + suffix only. PR has no postal code.
        if let Some(pr) = pr_by_key.get(&key) {
            addr.apply_pr_match(pr);
        }
        if let Some(dgeq) = dgeq_by_key.get(&key) {
            addr.add_data_source("DGEQ");
            addr.merge_foreign_keys(dgeq);
            addr.merge_postal_info(dgeq, false);
        }
        if let Some(osm) = osm_by_key.get(&key) {
            addr.add_data_source("OpenStreetMap");
            addr.merge_foreign_keys(osm);
        }
        if let Some(oda) = oda_by_key.get(&key) {
            addr.add_data_source("Statistics Canada ODA");
            addr.merge_foreign_keys(oda);
        }

        all_addresses.insert(key, addr);
    }

    let mut addresses: Vec<UniqueAddress> = all_addresses.into_values().collect();
    addresses.sort_by_key(|addr| (addr.civic_number, addr.civic_number_suffix.clone()));

    let with_exact_pr = addresses.iter().filter(|addr| addr.has_exact_pr_match()).count();
    let with_all_sources = addresses
        .iter()
        .filter(|addr| addr.has_all_required_sources())
        .count();

    println!(
        "    RQA unitless unique: {} | skipped with unit: {} | exact PR: {} | required sources: {} (PR {} | DGEQ {} | OSM {}; ODA ignored: {})",
        addresses.len(),
        rqa_with_unit,
        with_exact_pr,
        with_all_sources,
        pr_by_key.len(),
        dgeq_by_key.len(),
        osm_by_key.len(),
        oda_by_key.len()
    );

    Ok(addresses)
}

/// Legacy merge of every source, including fuzzy PR matching. Unused while the
/// first address-validator slice is RQA-first and unitless.
#[allow(dead_code)]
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
    let rqa_addresses = fetch_rqa_addresses(municipality_code, normalized_street_name).await?;
    let osm_addresses = fetch_osm_addresses(municipality_code, normalized_street_name).await?;
    let oda_addresses =
        fetch_stat_can_oda_addresses(municipality_code, normalized_street_name).await?;

    println!(
        "    Addresses count: ODA: {} | DGEQ: {} | PR: {} | RQA: {} | OSM: {}",
        oda_addresses.len(),
        dgeq_addresses.len(),
        pr_addresses.len(),
        rqa_addresses.len(),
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

    for mut addr in rqa_addresses {
        addr.add_data_source("RQA");
        let key = addr.get_unique_key();
        if let Some(existing) = all_addresses.get_mut(&key) {
            existing.add_data_source("RQA");
            existing.merge_foreign_keys(&addr);
            existing.merge_postal_info(&addr, true);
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
    let pr_table = get_full_property_registry_table();
    let query = format!(
        r#"
        SELECT
            v.civic_number,
            v.unit_number,
            v.civic_number_suffix,
            v.normalized_street_name,
            v.id,
            v.id_provinc,
            ST_Y(pr.geog::geometry) AS latitude,
            ST_X(pr.geog::geometry) AS longitude,
            pr.geog_changed_entrance_aligned
        FROM {} v
        LEFT JOIN {} pr ON pr.id_provinc = v.id_provinc
        WHERE v.municipality_code = $1
        AND v.normalized_street_name = $2
        AND v.civic_number IS NOT NULL
        ORDER BY v.civic_number, v.unit_number
    "#,
        pr_addresses_view, pr_table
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
            address.pr_latitude = optional_f64(&row, "latitude");
            address.pr_longitude = optional_f64(&row, "longitude");
            address.pr_geog_changed_entrance_aligned =
                optional_bool(&row, "geog_changed_entrance_aligned");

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

/// Fetch RQA addresses for a street
async fn fetch_rqa_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;

    let rqa_addresses_view = get_full_rqa_addresses_view();
    let rqa_table = get_full_rqa_addresses_table();
    let query = format!(
        r#"
        SELECT
            v.civic_number,
            v.unit_number,
            v.civic_number_suffix,
            v.normalized_street_name,
            v.address_postal_code,
            v.rqa_id,
            r.latitude,
            r.longitude
        FROM {} v
        LEFT JOIN {} r ON r.identifiant_unique_adresse = v.rqa_id
        WHERE v.address_municipality_code = $1
        AND v.normalized_street_name = $2
        AND v.civic_number IS NOT NULL
        ORDER BY v.civic_number, v.unit_number
    "#,
        rqa_addresses_view, rqa_table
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
            let postal_code: Option<String> = row
                .try_get::<Option<String>, _>("address_postal_code")?
                .and_then(|pc| {
                    let trimmed = pc.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                });
            let rqa_id: Option<String> = row.try_get("rqa_id")?;

            let mut address = UniqueAddress::new_with_postal(
                civic_number,
                unit_number,
                civic_suffix,
                normalized,
                municipality_code,
                postal_code,
                None,
            );
            address.rqa_latitude = optional_f64(&row, "latitude");
            address.rqa_longitude = optional_f64(&row, "longitude");

            if let Some(id) = rqa_id {
                address.add_rqa_id(id);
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
