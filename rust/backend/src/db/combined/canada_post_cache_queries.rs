//! Database queries for Canada Post cache operations

use anyhow::Result;
use shared::types::canada_post_cache::{CanadaPostCacheEntry, DbCanadaPostCacheEntry};
use sqlx::{Postgres, Row, Transaction};

use crate::db::get_shared_pool;
use shared::config;

/// Get cache table name with schema
fn get_cache_table() -> String {
    format!(
        "{}.canada_post_cache",
        config::get_env_value("DB_COMBINED_SCHEMA", "public")
    )
}

/// Generate cache key for lookup
pub fn generate_cache_key(
    input_address: &str,
    input_civic_number: i32,
    input_civic_suffix: Option<&str>,
) -> String {
    format!(
        "{}-{}-{}",
        input_address,
        input_civic_number,
        input_civic_suffix.unwrap_or("")
    )
}

/// Look up a cached Canada Post response
pub async fn get_cached_response(
    input_address: &str,
    input_civic_number: i32,
    input_civic_suffix: Option<&str>,
) -> Result<Option<CanadaPostCacheEntry>> {
    let pool = get_shared_pool(None).await;
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        SELECT 
            id, uuid::TEXT as uuid, input_address, input_postal_code, input_civic_number, input_civic_suffix,
            cp_response_text, cp_response_description, is_valid_match,
            cp_civic_number, cp_civic_suffix, cp_postal_code, cp_municipality, cp_province,
            api_success, api_error_message, api_response_time_ms,
            cached_at, last_used_at, use_count
        FROM {}
        WHERE input_address = $1 
        AND input_civic_number = $2 
        AND input_civic_suffix IS NOT DISTINCT FROM $3
        AND cached_at > NOW() - INTERVAL '30 days'
        ORDER BY cached_at DESC
        LIMIT 1
        "#,
        cache_table
    );

    let row = sqlx::query(&query)
        .bind(input_address)
        .bind(input_civic_number)
        .bind(input_civic_suffix)
        .fetch_optional(&pool)
        .await?;

    if let Some(row) = row {
        let db_entry = DbCanadaPostCacheEntry {
            id: row.get("id"),
            uuid: row.get("uuid"),
            input_address: row.get("input_address"),
            input_postal_code: row.get("input_postal_code"),
            input_civic_number: row.get("input_civic_number"),
            input_civic_suffix: row.get("input_civic_suffix"),
            cp_response_text: row.get("cp_response_text"),
            cp_response_description: row.get("cp_response_description"),
            is_valid_match: row.get("is_valid_match"),
            cp_civic_number: row.get("cp_civic_number"),
            cp_civic_suffix: row.get("cp_civic_suffix"),
            cp_postal_code: row.get("cp_postal_code"),
            cp_municipality: row.get("cp_municipality"),
            cp_province: row.get("cp_province"),
            api_success: row.get("api_success"),
            api_error_message: row.get("api_error_message"),
            api_response_time_ms: row.get("api_response_time_ms"),
            cached_at: row.get("cached_at"),
            last_used_at: row.get("last_used_at"),
            use_count: row.get("use_count"),
        };

        // Update last_used_at and use_count
        update_cache_usage(db_entry.id).await?;

        Ok(Some(CanadaPostCacheEntry::from(db_entry)))
    } else {
        Ok(None)
    }
}

/// Update cache entry usage statistics
async fn update_cache_usage(cache_id: i32) -> Result<()> {
    let pool = get_shared_pool(None).await;
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        UPDATE {}
        SET last_used_at = NOW(), use_count = use_count + 1
        WHERE id = $1
        "#,
        cache_table
    );

    sqlx::query(&query).bind(cache_id).execute(&pool).await?;

    Ok(())
}

/// Insert a new cache entry
pub async fn insert_cache_entry(entry: &CanadaPostCacheEntry) -> Result<i32> {
    let pool = get_shared_pool(None).await;
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            input_address, input_postal_code, input_civic_number, input_civic_suffix,
            cp_response_text, cp_response_description, is_valid_match,
            cp_civic_number, cp_civic_suffix, cp_postal_code, cp_municipality, cp_province,
            api_success, api_error_message, api_response_time_ms
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        RETURNING id
        "#,
        cache_table
    );

    let row = sqlx::query(&query)
        .bind(&entry.input_address)
        .bind(&entry.input_postal_code)
        .bind(entry.input_civic_number)
        .bind(&entry.input_civic_suffix)
        .bind(&entry.cp_response_text)
        .bind(&entry.cp_response_description)
        .bind(entry.is_valid_match)
        .bind(entry.cp_civic_number)
        .bind(&entry.cp_civic_suffix)
        .bind(&entry.cp_postal_code)
        .bind(&entry.cp_municipality)
        .bind(&entry.cp_province)
        .bind(entry.api_success)
        .bind(&entry.api_error_message)
        .bind(entry.api_response_time_ms)
        .fetch_one(&pool)
        .await?;

    Ok(row.get("id"))
}

/// Insert a cache entry within a transaction
pub async fn insert_cache_entry_with_transaction(
    entry: &CanadaPostCacheEntry,
    tx: &mut Transaction<'_, Postgres>,
) -> Result<i32> {
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        INSERT INTO {} (
            input_address, input_postal_code, input_civic_number, input_civic_suffix,
            cp_response_text, cp_response_description, is_valid_match,
            cp_civic_number, cp_civic_suffix, cp_postal_code, cp_municipality, cp_province,
            api_success, api_error_message, api_response_time_ms
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
        RETURNING id
        "#,
        cache_table
    );

    let row = sqlx::query(&query)
        .bind(&entry.input_address)
        .bind(&entry.input_postal_code)
        .bind(entry.input_civic_number)
        .bind(&entry.input_civic_suffix)
        .bind(&entry.cp_response_text)
        .bind(&entry.cp_response_description)
        .bind(entry.is_valid_match)
        .bind(entry.cp_civic_number)
        .bind(&entry.cp_civic_suffix)
        .bind(&entry.cp_postal_code)
        .bind(&entry.cp_municipality)
        .bind(&entry.cp_province)
        .bind(entry.api_success)
        .bind(&entry.api_error_message)
        .bind(entry.api_response_time_ms)
        .fetch_one(&mut **tx)
        .await?;

    Ok(row.get("id"))
}

/// Get cache statistics
pub async fn get_cache_stats() -> Result<CacheStats> {
    let pool = get_shared_pool(None).await;
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        SELECT 
            COUNT(*) as total_entries,
            COUNT(CASE WHEN api_success = true THEN 1 END) as successful_entries,
            COUNT(CASE WHEN is_valid_match = true THEN 1 END) as valid_matches,
            AVG(api_response_time_ms) as avg_response_time_ms,
            SUM(use_count) as total_usage_count,
            COUNT(CASE WHEN cached_at > NOW() - INTERVAL '1 day' THEN 1 END) as entries_last_24h,
            COUNT(CASE WHEN cached_at > NOW() - INTERVAL '7 days' THEN 1 END) as entries_last_7d
        FROM {}
        "#,
        cache_table
    );

    let row = sqlx::query(&query).fetch_one(&pool).await?;

    Ok(CacheStats {
        total_entries: row.get::<i64, _>("total_entries") as u64,
        successful_entries: row.get::<i64, _>("successful_entries") as u64,
        valid_matches: row.get::<i64, _>("valid_matches") as u64,
        avg_response_time_ms: row.get::<Option<f64>, _>("avg_response_time_ms"),
        total_usage_count: row.get::<i64, _>("total_usage_count") as u64,
        entries_last_24h: row.get::<i64, _>("entries_last_24h") as u64,
        entries_last_7d: row.get::<i64, _>("entries_last_7d") as u64,
    })
}

/// Clean up old cache entries (older than 90 days)
pub async fn cleanup_old_cache_entries() -> Result<u64> {
    let pool = get_shared_pool(None).await;
    let cache_table = get_cache_table();

    let query = format!(
        r#"
        DELETE FROM {}
        WHERE cached_at < NOW() - INTERVAL '90 days'
        "#,
        cache_table
    );

    let result = sqlx::query(&query).execute(&pool).await?;
    Ok(result.rows_affected())
}

/// Cache statistics structure
#[derive(Debug)]
pub struct CacheStats {
    pub total_entries: u64,
    pub successful_entries: u64,
    pub valid_matches: u64,
    pub avg_response_time_ms: Option<f64>,
    pub total_usage_count: u64,
    pub entries_last_24h: u64,
    pub entries_last_7d: u64,
}

impl CacheStats {
    pub fn success_rate(&self) -> f64 {
        if self.total_entries > 0 {
            self.successful_entries as f64 / self.total_entries as f64 * 100.0
        } else {
            0.0
        }
    }

    pub fn valid_match_rate(&self) -> f64 {
        if self.successful_entries > 0 {
            self.valid_matches as f64 / self.successful_entries as f64 * 100.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_key_generation() {
        assert_eq!(
            generate_cache_key("123 Main St", 123, Some("A")),
            "123 Main St-123-A"
        );
        assert_eq!(
            generate_cache_key("123 Main St", 123, None),
            "123 Main St-123-"
        );
    }
}
