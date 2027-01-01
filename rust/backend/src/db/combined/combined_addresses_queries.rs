//! Database queries for combined addresses table operations

use anyhow::Result;
use shared::config;
use shared::types::address_validation::UniqueAddress;
use shared::types::combined_addresses::{CombinedAddress, DbCombinedAddress};
use shared::types::combined_streets::CombinedStreet;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashSet;

use super::connection::{get_full_combined_addresses_table, get_schema};
use crate::db::get_shared_pool;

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
            is_in_rqa, is_in_oda, dgeq_no_sequence,
            stat_can_oda_original_id, geog, updated_at, rqa_id, geog_entrance_aligned,
            geog_approximate, geog_approximate_max_error_distance_m
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
            ST_GeogFromText($15), NULL, $16, $17, $18, $19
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
        .bind(address.dgeq_no_sequence)
        .bind(&address.stat_can_oda_original_id)
        .bind(&address.geog)
        .bind(&address.rqa_id)
        .bind(address.geog_entrance_aligned)
        .bind(address.geog_approximate)
        .bind(address.geog_approximate_max_error_distance_m)
        .fetch_one(&mut **transaction)
        .await?;

    let address_id: i32 = row.get("id");

    // Insert join table records for many-to-many relationships
    insert_join_table_records_with_transaction(address_id, address, transaction).await?;

    Ok(address_id)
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
    let pool = get_shared_pool().await;

    let table_name = get_full_combined_addresses_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid, combined_street_id, unit_number, civic_number,
            civic_number_suffix, municipality_code, postal_code, postal_municipality_name,
            is_in_pr, is_in_dgeq, is_in_osm, is_in_rqa, is_in_oda,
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
    let pool = get_shared_pool().await;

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
            unit_number.map(|u| u.to_string()).unwrap_or_default(),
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
    addresses: &[UniqueAddress],
) -> Result<usize> {
    let pool = get_shared_pool().await;
    let mut transaction = pool.begin().await?;
    let result =
        save_validated_addresses_with_transaction(street, addresses, &mut transaction).await?;
    transaction.commit().await?;
    Ok(result)
}

/// Save addresses that meet validation criteria to combined_addresses table using a transaction
pub async fn save_validated_addresses_with_transaction(
    street: &CombinedStreet,
    addresses: &[UniqueAddress],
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

    for address in addresses {
        if address.meets_save_criteria() {
            let combined_address =
                CombinedAddress::from_validation_result(combined_street_id, address);

            match insert_combined_address_with_transaction(&combined_address, transaction).await {
                Ok(address_id) => {
                    println!(
                        "      ✅ Saved validated address: {} {} (ID: {})",
                        address.civic_number,
                        address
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
                        address.civic_number,
                        address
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

/// New point of an already-saved combined address
pub struct GeogUpdate {
    pub id: i32,
    /// Point as WKT
    pub wkt: String,
    /// The point is on the building entrance
    pub entrance_aligned: Option<bool>,
    /// The point is only approximate
    pub approximate: Option<bool>,
    /// Largest distance between the approximate point and the right one, in metres
    pub max_error_m: Option<i32>,
}

/// Overwrite geog on already-saved rows (null or different from current PR).
///
/// One `UPDATE` for all the rows; when an id is given twice, only one of its points is kept.
///
/// * `updates` - New point of each combined address
///
/// Returns the number of updated rows.
pub async fn update_combined_address_geogs(updates: &[GeogUpdate]) -> Result<usize> {
    if updates.is_empty() {
        return Ok(0);
    }

    let pool = get_shared_pool().await;
    let query = format!(
        "UPDATE {} AS address
         SET geog = ST_GeogFromText(new.wkt), geog_entrance_aligned = new.entrance_aligned,
             geog_approximate = new.approximate, geog_approximate_max_error_distance_m = new.max_error_m
         FROM unnest($1::int[], $2::text[], $3::bool[], $4::bool[], $5::int[])
             AS new(id, wkt, entrance_aligned, approximate, max_error_m)
         WHERE address.id = new.id",
        get_full_combined_addresses_table()
    );
    let result = sqlx::query(&query)
        .bind(updates.iter().map(|update| update.id).collect::<Vec<_>>())
        .bind(
            updates
                .iter()
                .map(|update| update.wkt.as_str())
                .collect::<Vec<_>>(),
        )
        .bind(
            updates
                .iter()
                .map(|update| update.entrance_aligned)
                .collect::<Vec<_>>(),
        )
        .bind(Vec::from_iter(
            updates.iter().map(|update| update.approximate),
        ))
        .bind(Vec::from_iter(
            updates.iter().map(|update| update.max_error_m),
        ))
        .execute(&pool)
        .await?;
    Ok(result.rows_affected() as usize)
}

pub fn existing_combined_key(addr: &UniqueAddress, combined_street_id: i32) -> String {
    format!(
        "{}-{}-{}-{}",
        addr.civic_number,
        addr.unit_number.map(|u| u.to_string()).unwrap_or_default(),
        addr.civic_number_suffix.as_deref().unwrap_or(""),
        combined_street_id
    )
}
