use anyhow::Result;
use shared::types::address_validation::{pr_matricule, UniqueAddress, MATRICULE_LENGTH};
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::Query;
use sqlx::Postgres;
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
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_addresses_table;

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

/// Unitless property registry addresses by (unit matricule, civic+suffix key)
fn index_unitless_by_unit_and_civic(
    addresses: Vec<UniqueAddress>,
) -> HashMap<(String, String), UniqueAddress> {
    let mut map = HashMap::new();
    for addr in addresses.into_iter().filter(UniqueAddress::is_unitless) {
        for id_provinc in addr.pr_id_provincs.clone() {
            map.entry((
                pr_matricule(&id_provinc).to_string(),
                addr.civic_match_key(),
            ))
            .or_insert_with(|| addr.clone());
        }
    }
    map
}

/// Property registry address of an unitless RQA address: the unit of its matricule (in the municipality) when it
/// has the same civic number and suffix, else the same civic number and suffix on the street
fn find_pr_match<'a>(
    rqa: &UniqueAddress,
    pr_by_unit: &'a HashMap<(String, String), UniqueAddress>,
    pr_by_key: &'a HashMap<String, UniqueAddress>,
) -> Option<&'a UniqueAddress> {
    let key = rqa.civic_match_key();
    rqa.rqa_matricule
        .as_ref()
        .and_then(|matricule| pr_by_unit.get(&(matricule.clone(), key.clone())))
        .or_else(|| pr_by_key.get(&key))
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
    // Units of the RQA matricules, which can be on a street spelled differently in the property registry
    let rqa_matricules: Vec<String> = rqa_addresses
        .iter()
        .filter_map(|addr| addr.rqa_matricule.clone())
        .collect();
    let pr_by_unit = index_unitless_by_unit_and_civic(
        fetch_property_registry_addresses_of_units(municipality_code, &rqa_matricules).await?,
    );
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
        if let Some(pr) = find_pr_match(&addr, &pr_by_unit, &pr_by_key) {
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

    let with_exact_pr = addresses
        .iter()
        .filter(|addr| addr.has_exact_pr_match())
        .count();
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

/// Run an address query of a municipality and build one address per row with a civic number
///
/// * `query` - SELECT with its bound parameters, returning `civic_number`, `unit_number` (TEXT or
///   INTEGER), `civic_number_suffix`, `normalized_street_name` and the source columns
/// * `municipality_code` - Municipality of the addresses
/// * `add_source_fields` - Copies the source columns (foreign keys, postal code, coordinates)
///   onto the address
async fn fetch_street_addresses(
    query: Query<'_, Postgres, PgArguments>,
    municipality_code: i32,
    add_source_fields: impl Fn(&PgRow, &mut UniqueAddress) -> Result<(), sqlx::Error>,
) -> Result<Vec<UniqueAddress>> {
    let pool = get_shared_pool(None).await;
    let rows = query.fetch_all(&pool).await?;

    let mut addresses = Vec::new();
    for row in rows {
        let Some(civic_number) = row.try_get::<Option<i32>, _>("civic_number")? else {
            continue;
        };
        let mut address = UniqueAddress::new(
            civic_number,
            extract_unit_number(&row)?,
            row.try_get("civic_number_suffix")?,
            row.try_get("normalized_street_name")?,
            municipality_code,
        );
        add_source_fields(&row, &mut address)?;
        addresses.push(address);
    }

    Ok(addresses)
}

/// Fetch DGEQ addresses for a street
async fn fetch_dgeq_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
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
    fetch_street_addresses(
        sqlx::query(&query)
            .bind(municipality_code)
            .bind(normalized_street_name),
        municipality_code,
        |row, address| {
            // Set DGEQ foreign key
            address.dgeq_no_sequence = row.try_get("no_sequence")?;
            address.postal_code = row.try_get("postal_code")?;
            address.postal_municipality_name = row.try_get("municipality_name_postal")?;
            Ok(())
        },
    )
    .await
}

/// Property registry addresses of the municipality (`$1`) matching `where_clause`, with the
/// coordinates of their unit
fn pr_addresses_query(where_clause: &str) -> String {
    format!(
        r#"
        SELECT
            v.civic_number,
            v.unit_number,
            v.civic_number_suffix,
            -- NULL when the property registry street is not linked to a street: its units can still
            -- match an RQA matricule
            COALESCE(v.normalized_street_name, '') AS normalized_street_name,
            v.id,
            v.id_provinc,
            ST_Y(pr.geog::geometry) AS latitude,
            ST_X(pr.geog::geometry) AS longitude,
            pr.geog_changed_entrance_aligned
        FROM {} v
        LEFT JOIN {} pr ON pr.id_provinc = v.id_provinc
        WHERE v.municipality_code = $1
        AND {where_clause}
        AND v.civic_number IS NOT NULL
        ORDER BY v.civic_number, v.unit_number
    "#,
        get_full_pr_addresses_view(),
        get_full_property_registry_table()
    )
}

/// Copy the property registry unit and its coordinates onto the address
fn add_pr_fields(row: &PgRow, address: &mut UniqueAddress) -> Result<(), sqlx::Error> {
    address.pr_latitude = optional_f64(row, "latitude");
    address.pr_longitude = optional_f64(row, "longitude");
    address.pr_geog_changed_entrance_aligned = optional_bool(row, "geog_changed_entrance_aligned");
    if let Some(id_prov) = row.try_get::<Option<String>, _>("id_provinc")? {
        address.pr_id_provincs.push(id_prov);
    }
    Ok(())
}

/// Fetch Property Registry addresses for a street
async fn fetch_property_registry_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let query = pr_addresses_query("v.normalized_street_name = $2");
    fetch_street_addresses(
        sqlx::query(&query)
            .bind(municipality_code)
            .bind(normalized_street_name),
        municipality_code,
        add_pr_fields,
    )
    .await
}

/// Fetch the Property Registry addresses of the units of these matricules in the municipality, whatever their street
/// name
async fn fetch_property_registry_addresses_of_units(
    municipality_code: i32,
    matricules: &[String],
) -> Result<Vec<UniqueAddress>> {
    let query = pr_addresses_query(&format!(
        "right(v.id_provinc, {MATRICULE_LENGTH}) = ANY($2)"
    ));
    fetch_street_addresses(
        sqlx::query(&query).bind(municipality_code).bind(matricules),
        municipality_code,
        add_pr_fields,
    )
    .await
}

/// Fetch RQA addresses for a street
async fn fetch_rqa_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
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
            r.longitude,
            r.matricule_unite_evaluation AS matricule
        FROM {} v
        LEFT JOIN {} r ON r.identifiant_unique_adresse = v.rqa_id
        WHERE v.address_municipality_code = $1
        AND v.normalized_street_name = $2
        AND v.civic_number IS NOT NULL
        ORDER BY v.civic_number, v.unit_number
    "#,
        rqa_addresses_view, rqa_table
    );

    fetch_street_addresses(
        sqlx::query(&query)
            .bind(municipality_code)
            .bind(normalized_street_name),
        municipality_code,
        |row, address| {
            address.postal_code = row
                .try_get::<Option<String>, _>("address_postal_code")?
                .map(|pc| pc.trim().to_string())
                .filter(|pc| !pc.is_empty());
            address.rqa_latitude = optional_f64(row, "latitude");
            address.rqa_longitude = optional_f64(row, "longitude");
            address.rqa_matricule = row.try_get("matricule")?;
            if let Some(id) = row.try_get::<Option<String>, _>("rqa_id")? {
                address.add_rqa_id(id);
            }
            Ok(())
        },
    )
    .await
}

/// Fetch OpenStreetMap addresses for a street
async fn fetch_osm_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let osm_addresses_view = get_full_osm_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            osm_id
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        osm_addresses_view
    );

    fetch_street_addresses(
        sqlx::query(&query)
            .bind(municipality_code)
            .bind(normalized_street_name),
        municipality_code,
        |row, address| {
            // Set OSM foreign keys
            if let Some(osm_id) = row.try_get::<Option<String>, _>("osm_id")? {
                address.osm_ids.push(osm_id);
            }
            Ok(())
        },
    )
    .await
}

/// Fetch Statistics Canada ODA addresses for a street
async fn fetch_stat_can_oda_addresses(
    municipality_code: i32,
    normalized_street_name: &str,
) -> Result<Vec<UniqueAddress>> {
    let oda_addresses_view = get_full_oda_addresses_view();
    let query = format!(
        r#"
        SELECT 
            civic_number,
            unit_number,
            civic_number_suffix,
            normalized_street_name,
            original_id
        FROM {}
        WHERE municipality_code = $1
        AND normalized_street_name = $2
        AND civic_number IS NOT NULL
        ORDER BY civic_number, unit_number
    "#,
        oda_addresses_view
    );

    fetch_street_addresses(
        sqlx::query(&query)
            .bind(municipality_code)
            .bind(normalized_street_name),
        municipality_code,
        |row, address| {
            // Set Statistics Canada ODA foreign keys
            address.stat_can_oda_original_id = row.try_get("original_id")?;
            Ok(())
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Property registry units of the municipality 19068: municipality code, then the matricule
    const UNIT_1: &str = "19068000000000000000001";
    const UNIT_2: &str = "19068000000000000000002";

    /// Unitless address at `civic` with a suffix, linked to the property registry unit `id_provinc`
    fn pr_address(civic: i32, suffix: Option<&str>, id_provinc: &str) -> UniqueAddress {
        let mut address = UniqueAddress::new(
            civic,
            None,
            suffix.map(str::to_string),
            "rue principale".to_string(),
            19068,
        );
        address.pr_id_provincs.push(id_provinc.to_string());
        address
    }

    #[test]
    fn test_find_pr_match() {
        // Unit 1 of the matricule has 10 and 12A; unit 2, on the street, has 10 and 14
        let pr_by_unit = index_unitless_by_unit_and_civic(vec![
            pr_address(10, None, UNIT_1),
            pr_address(12, Some("A"), UNIT_1),
            pr_address(10, None, UNIT_2),
        ]);
        let pr_by_key = index_unitless_by_civic(vec![
            pr_address(10, None, UNIT_2),
            pr_address(14, None, UNIT_2),
        ]);
        let matricule_1 = Some(pr_matricule(UNIT_1));
        // (label, RQA civic, suffix, its matricule, expected property registry unit)
        let cases = [
            (
                "unit of the matricule first",
                10,
                None,
                matricule_1,
                Some(UNIT_1),
            ),
            (
                "unit of the matricule, same suffix",
                12,
                Some("a"),
                matricule_1,
                Some(UNIT_1),
            ),
            (
                "civic not in the unit: street",
                14,
                None,
                matricule_1,
                Some(UNIT_2),
            ),
            (
                "matricule of another unit: street",
                10,
                None,
                Some("000000000000000003"),
                Some(UNIT_2),
            ),
            ("without matricule: street", 10, None, None, Some(UNIT_2)),
            (
                "suffix not in the unit nor the street",
                12,
                None,
                matricule_1,
                None,
            ),
        ];
        for (label, civic, suffix, matricule, expected) in cases {
            let mut rqa = UniqueAddress::new(
                civic,
                None,
                suffix.map(str::to_string),
                "rue principale".to_string(),
                19068,
            );
            rqa.rqa_matricule = matricule.map(str::to_string);
            let found = find_pr_match(&rqa, &pr_by_unit, &pr_by_key)
                .map(|pr| pr.pr_id_provincs[0].as_str());
            assert_eq!(found, expected, "{label}");
        }
    }
}
