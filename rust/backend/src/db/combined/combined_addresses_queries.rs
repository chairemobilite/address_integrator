//! Database queries for combined addresses table operations

use anyhow::Result;
use shared::config;
use shared::types::address_validation::{AddressValidationResult, UniqueAddress};
use shared::types::combined_addresses::{CombinedAddress, DbCombinedAddress};
use shared::types::combined_streets::CombinedStreet;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashSet;

use super::connection::{get_full_combined_addresses_table, get_schema};
use crate::db::get_shared_pool;

/// Insert a new combined address into the database
pub async fn insert_combined_address(address: &CombinedAddress) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let result = insert_combined_address_with_transaction(address, &mut transaction).await?;
    transaction.commit().await?;
    Ok(result)
}

/// Insert a new combined address into the database using a transaction
pub async fn insert_combined_address_with_transaction(
    address: &CombinedAddress,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<i32> {
    let table_name = get_full_combined_addresses_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            combined_street_id, unit_number, civic_number, civic_number_suffix,
            municipality_code, postal_code, postal_municipality_name, is_in_pr, is_in_dgeq, is_in_osm,
            is_in_rqa, is_in_oda, is_in_cp, dgeq_no_sequence,
            stat_can_oda_id, stat_can_oda_original_id, canada_post_id,
            canada_post_full_address, geog, updated_at, rqa_id
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
            ST_GeogFromText($19), NULL, $20
        )
        RETURNING id
        "#,
        table_name
    );

    let row = sqlx::query(&query)
        .bind(address.combined_street_id)
        .bind(address.unit_number)
        .bind(address.civic_number)
        .bind(&address.civic_number_suffix)
        .bind(address.municipality_code)
        .bind(&address.postal_code)
        .bind(&address.postal_municipality_name)
        .bind(address.is_in_pr)
        .bind(address.is_in_dgeq)
        .bind(address.is_in_osm)
        .bind(address.is_in_rqa)
        .bind(address.is_in_oda)
        .bind(address.is_in_cp)
        .bind(address.dgeq_no_sequence)
        .bind(address.stat_can_oda_id)
        .bind(&address.stat_can_oda_original_id)
        .bind(&address.canada_post_id)
        .bind(&address.canada_post_full_address)
        .bind(&address.geog)
        .bind(&address.rqa_id)
        .fetch_one(&mut **transaction)
        .await?;

    let address_id: i32 = row.get("id");

    // Insert join table records for many-to-many relationships
    insert_join_table_records_with_transaction(address_id, address, transaction).await?;

    Ok(address_id)
}

/// Insert records into join tables for many-to-many relationships
#[allow(dead_code)]
async fn insert_join_table_records(
    combined_address_id: i32,
    address: &CombinedAddress,
) -> Result<()> {
    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    insert_join_table_records_with_transaction(combined_address_id, address, &mut transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// Insert records into join tables for many-to-many relationships using a transaction
async fn insert_join_table_records_with_transaction(
    combined_address_id: i32,
    address: &CombinedAddress,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<()> {
    let schema = get_schema();

    let combined_addresses_table =
        config::get_env_value("DB_COMBINED_TABLE_ADDRESSES", "combined_addresses");

    // Insert Property Registry address IDs
    for pr_address_id in &address.pr_address_ids {
        let pr_ids_table = format!("{}_pr_ids", combined_addresses_table);
        let query = format!(
            r#"
            INSERT INTO "{}"."{}" (combined_address_id, pr_address_id)
            VALUES ($1, $2)
            ON CONFLICT (combined_address_id, pr_address_id) DO NOTHING
            "#,
            schema, pr_ids_table
        );

        sqlx::query(&query)
            .bind(combined_address_id)
            .bind(pr_address_id)
            .execute(&mut **transaction)
            .await?;
    }

    // Insert Property Registry id_provincs
    for pr_id_provinc in &address.pr_id_provincs {
        let pr_id_provincs_table = format!("{}_pr_id_provincs", combined_addresses_table);
        let query = format!(
            r#"
            INSERT INTO "{}"."{}" (combined_address_id, pr_id_provinc)
            VALUES ($1, $2)
            ON CONFLICT (combined_address_id, pr_id_provinc) DO NOTHING
            "#,
            schema, pr_id_provincs_table
        );

        sqlx::query(&query)
            .bind(combined_address_id)
            .bind(pr_id_provinc)
            .execute(&mut **transaction)
            .await?;
    }

    // Insert OSM internal IDs
    for osm_internal_id in &address.osm_internal_ids {
        let osm_int_ids_table = format!("{}_osm_int_ids", combined_addresses_table);
        let query = format!(
            r#"
            INSERT INTO "{}"."{}" (combined_address_id, osm_internal_id)
            VALUES ($1, $2)
            ON CONFLICT (combined_address_id, osm_internal_id) DO NOTHING
            "#,
            schema, osm_int_ids_table
        );

        sqlx::query(&query)
            .bind(combined_address_id)
            .bind(osm_internal_id)
            .execute(&mut **transaction)
            .await?;
    }

    // Insert OSM IDs (string format)
    for osm_id in &address.osm_ids {
        let osm_ids_table = format!("{}_osm_ids", combined_addresses_table);
        let query = format!(
            r#"
            INSERT INTO "{}"."{}" (combined_address_id, osm_id)
            VALUES ($1, $2)
            ON CONFLICT (combined_address_id, osm_id) DO NOTHING
            "#,
            schema, osm_ids_table
        );

        sqlx::query(&query)
            .bind(combined_address_id)
            .bind(osm_id)
            .execute(&mut **transaction)
            .await?;
    }

    Ok(())
}

/// Fetch existing combined addresses for a municipality and street
pub async fn get_existing_combined_addresses_for_street(
    municipality_code: i32,
    combined_street_id: i32,
) -> Result<Vec<DbCombinedAddress>> {
    let pool = get_shared_pool(None).await;

    let table_name = get_full_combined_addresses_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid, combined_street_id, unit_number, civic_number,
            civic_number_suffix, municipality_code, postal_code, postal_municipality_name,
            is_in_pr, is_in_dgeq, is_in_osm, is_in_rqa, is_in_oda, is_in_cp,
            ST_Y(geog::geometry) AS latitude,
            ST_X(geog::geometry) AS longitude
        FROM {}
        WHERE municipality_code = $1 AND combined_street_id = $2
        ORDER BY civic_number, unit_number
        "#,
        table_name
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(combined_street_id)
        .fetch_all(&pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        addresses.push(DbCombinedAddress {
            id: row.get("id"),
            uuid: row.get("uuid"),
            combined_street_id: row.get("combined_street_id"),
            unit_number: row.get("unit_number"),
            civic_number: row.get("civic_number"),
            civic_number_suffix: row.get("civic_number_suffix"),
            municipality_code: row.get("municipality_code"),
            postal_code: row.get("postal_code"),
            postal_municipality_name: row.get("postal_municipality_name"),
            is_in_pr: row.get("is_in_pr"),
            is_in_dgeq: row.get("is_in_dgeq"),
            is_in_osm: row.get("is_in_osm"),
            is_in_rqa: row.get("is_in_rqa"),
            is_in_oda: row.get("is_in_oda"),
            is_in_cp: row.get("is_in_cp"),
            latitude: row.try_get::<Option<f64>, _>("latitude").ok().flatten(),
            longitude: row.try_get::<Option<f64>, _>("longitude").ok().flatten(),
        });
    }

    Ok(addresses)
}

/// Get all existing high-quality combined addresses for a municipality (for filtering)
pub async fn get_existing_high_quality_addresses_for_municipality(
    municipality_code: i32,
) -> Result<HashSet<String>> {
    let pool = get_shared_pool(None).await;

    let table_name = get_full_combined_addresses_table();

    let query = format!(
        r#"
        SELECT 
            ca.combined_street_id, ca.unit_number, ca.civic_number, ca.civic_number_suffix
        FROM {} ca
        WHERE ca.municipality_code = $1
        AND ca.is_in_pr = true
        AND ca.is_in_rqa = true
        "#,
        table_name
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;

    let mut address_keys = HashSet::new();
    for row in rows {
        let combined_street_id: i32 = row.get("combined_street_id");
        let unit_number: Option<i32> = row.get("unit_number");
        let civic_number: i32 = row.get("civic_number");
        let civic_number_suffix: Option<String> = row.get("civic_number_suffix");

        let key = format!(
            "{}-{}-{}-{}",
            civic_number,
            unit_number
                .map(|u| u.to_string())
                .unwrap_or_else(|| "".to_string()),
            civic_number_suffix.as_deref().unwrap_or(""),
            combined_street_id
        );
        address_keys.insert(key);
    }

    Ok(address_keys)
}

/// Save addresses that meet validation criteria to combined_addresses table
pub async fn save_validated_addresses(
    street: &CombinedStreet,
    validation_results: &[AddressValidationResult],
    require_canada_post: bool,
) -> Result<usize> {
    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let result = save_validated_addresses_with_transaction(
        street,
        validation_results,
        require_canada_post,
        &mut transaction,
    )
    .await?;
    transaction.commit().await?;
    Ok(result)
}

/// Save addresses that meet validation criteria to combined_addresses table using a transaction
pub async fn save_validated_addresses_with_transaction(
    street: &CombinedStreet,
    validation_results: &[AddressValidationResult],
    require_canada_post: bool,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    let mut saved_count = 0;

    // Get the combined street ID
    let combined_street_id = match street.id {
        Some(id) => id,
        None => {
            println!("   ⚠️  Warning: Combined street has no ID, cannot save addresses");
            return Ok(0);
        }
    };

    for result in validation_results {
        if result
            .address
            .meets_save_criteria(require_canada_post, result.is_valid_in_canada_post)
        {
            let combined_address = CombinedAddress::from_validation_result(
                combined_street_id,
                &result.address,
                result.canada_post_response.clone(),
            );

            match insert_combined_address_with_transaction(&combined_address, transaction).await {
                Ok(address_id) => {
                    println!(
                        "      ✅ Saved validated address: {} {} (ID: {})",
                        result.address.civic_number,
                        result
                            .address
                            .unit_number
                            .map(|u| format!("Unit {}", u))
                            .unwrap_or_else(|| "".to_string()),
                        address_id
                    );
                    saved_count += 1;
                }
                Err(e) => {
                    println!(
                        "      ⚠️  Failed to save address {} {}: {}",
                        result.address.civic_number,
                        result
                            .address
                            .unit_number
                            .map(|u| format!("Unit {}", u))
                            .unwrap_or_else(|| "".to_string()),
                        e
                    );
                }
            }
        }
    }

    Ok(saved_count)
}

/// Overwrite geog on already-saved rows (null or different from current PR).
pub async fn update_combined_address_geogs(updates: &[(i32, String)]) -> Result<usize> {
    if updates.is_empty() {
        return Ok(0);
    }

    let pool = get_shared_pool(None).await;
    let mut transaction = pool.begin().await?;
    let table_name = get_full_combined_addresses_table();
    let query = format!(
        "UPDATE {} SET geog = ST_GeogFromText($1) WHERE id = $2",
        table_name
    );
    let mut updated = 0;

    for (id, wkt) in updates {
        let result = sqlx::query(&query)
            .bind(wkt)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        updated += result.rows_affected() as usize;
    }

    transaction.commit().await?;
    Ok(updated)
}

/// Filter out addresses that already exist in combined_addresses for a given street
pub fn filter_existing_addresses(
    addresses: Vec<UniqueAddress>,
    existing_combined_keys: &HashSet<String>,
    combined_street_id: i32,
) -> Vec<UniqueAddress> {
    let (_, remaining) =
        partition_existing_addresses(addresses, existing_combined_keys, combined_street_id);
    remaining
}

pub fn existing_combined_key(addr: &UniqueAddress, combined_street_id: i32) -> String {
    format!(
        "{}-{}-{}-{}",
        addr.civic_number,
        addr.unit_number
            .map(|u| u.to_string())
            .unwrap_or_else(|| "".to_string()),
        addr.civic_number_suffix.as_deref().unwrap_or(""),
        combined_street_id
    )
}

/// Partition addresses into already existing and remaining to validate
pub fn partition_existing_addresses(
    addresses: Vec<UniqueAddress>,
    existing_combined_keys: &HashSet<String>,
    combined_street_id: i32,
) -> (Vec<UniqueAddress>, Vec<UniqueAddress>) {
    addresses.into_iter().partition(|addr| {
        existing_combined_keys.contains(&existing_combined_key(addr, combined_street_id))
    })
}
