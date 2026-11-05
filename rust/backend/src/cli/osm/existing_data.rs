//! Count and delete the OSM streets, addresses and localized tags already imported for a municipality

use anyhow::Result;
use colored::Colorize;

use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{
    get_addresses_table, get_localized_tags_table, get_schema, get_streets_table,
};

/// Check if OSM data already exists for a municipality code with optional custom pool
pub async fn check_existing_osm_data(municipality_code: i32) -> Result<(usize, usize)> {
    let pool = get_shared_pool(None).await;
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();

    // Count existing streets
    let streets_query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, streets_table
    );

    let streets_count: i64 = sqlx::query_scalar(&streets_query)
        .bind(municipality_code)
        .fetch_one(&pool)
        .await?;

    // Count existing addresses
    let addresses_query = format!(
        r#"
        SELECT COUNT(*) as count
        FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, addresses_table
    );

    let addresses_count: i64 = sqlx::query_scalar(&addresses_query)
        .bind(municipality_code)
        .fetch_one(&pool)
        .await?;

    Ok((streets_count as usize, addresses_count as usize))
}

/// Delete existing OSM data for a municipality code with optional custom pool
pub async fn delete_existing_osm_data(municipality_code: i32) -> Result<(usize, usize)> {
    let pool = get_shared_pool(None).await;
    let schema = get_schema();
    let streets_table = get_streets_table();
    let addresses_table = get_addresses_table();
    let localized_tags_table = get_localized_tags_table();

    let mut transaction = pool.begin().await?;

    // Delete localized tags for streets that belong to this municipality
    let localized_tags_query = format!(
        r#"
        DELETE FROM "{}"."{}" 
        WHERE street_id IN (
            SELECT id FROM "{}"."{}" 
            WHERE municipality_code = $1
        )
        "#,
        schema, localized_tags_table, schema, streets_table
    );

    let localized_tags_deleted = sqlx::query(&localized_tags_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Delete streets
    let streets_query = format!(
        r#"
        DELETE FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, streets_table
    );

    let streets_deleted = sqlx::query(&streets_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    // Delete addresses
    let addresses_query = format!(
        r#"
        DELETE FROM "{}"."{}"
        WHERE municipality_code = $1
        "#,
        schema, addresses_table
    );

    let addresses_deleted = sqlx::query(&addresses_query)
        .bind(municipality_code)
        .execute(&mut *transaction)
        .await?
        .rows_affected();

    transaction.commit().await?;

    println!(
        "Deleted {} streets, {} addresses, and {} localized tags for municipality code {}",
        streets_deleted.to_string().green(),
        addresses_deleted.to_string().green(),
        localized_tags_deleted.to_string().green(),
        municipality_code.to_string().yellow()
    );

    Ok((streets_deleted as usize, addresses_deleted as usize))
}
