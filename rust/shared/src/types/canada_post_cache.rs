//! Types for Canada Post API response caching

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Canada Post cache entry for storing API responses
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanadaPostCacheEntry {
    pub id: Option<i32>,
    pub uuid: Option<String>,

    // Cache key fields
    pub input_address: String,
    pub input_postal_code: Option<String>,
    pub input_civic_number: i32,
    pub input_civic_suffix: Option<String>,

    // Canada Post API response data
    pub cp_response_text: Option<String>,
    pub cp_response_description: Option<String>,
    pub is_valid_match: bool,

    // Extracted response details
    pub cp_civic_number: Option<i32>,
    pub cp_civic_suffix: Option<String>,
    pub cp_postal_code: Option<String>,
    pub cp_municipality: Option<String>,
    pub cp_province: Option<String>,

    // API metadata
    pub api_success: bool,
    pub api_error_message: Option<String>,
    pub api_response_time_ms: Option<i32>,

    // Cache metadata
    pub cached_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub use_count: i32,
}

impl CanadaPostCacheEntry {
    /// Create a new cache entry from a successful Canada Post API response
    pub fn from_successful_response(
        input_address: String,
        input_postal_code: Option<String>,
        input_civic_number: i32,
        input_civic_suffix: Option<String>,
        cp_response_text: Option<String>,
        cp_response_description: Option<String>,
        is_valid_match: bool,
        cp_civic_number: Option<i32>,
        cp_civic_suffix: Option<String>,
        cp_postal_code: Option<String>,
        cp_municipality: Option<String>,
        cp_province: Option<String>,
        response_time_ms: Option<i32>,
    ) -> Self {
        Self {
            id: None,
            uuid: None,
            input_address,
            input_postal_code,
            input_civic_number,
            input_civic_suffix,
            cp_response_text,
            cp_response_description,
            is_valid_match,
            cp_civic_number,
            cp_civic_suffix,
            cp_postal_code,
            cp_municipality,
            cp_province,
            api_success: true,
            api_error_message: None,
            api_response_time_ms: response_time_ms,
            cached_at: None,    // Will be set by database
            last_used_at: None, // Will be set by database
            use_count: 1,
        }
    }

    /// Create a new cache entry from a failed Canada Post API call
    pub fn from_failed_response(
        input_address: String,
        input_postal_code: Option<String>,
        input_civic_number: i32,
        input_civic_suffix: Option<String>,
        error_message: String,
        response_time_ms: Option<i32>,
    ) -> Self {
        Self {
            id: None,
            uuid: None,
            input_address,
            input_postal_code,
            input_civic_number,
            input_civic_suffix,
            cp_response_text: None,
            cp_response_description: None,
            is_valid_match: false,
            cp_civic_number: None,
            cp_civic_suffix: None,
            cp_postal_code: None,
            cp_municipality: None,
            cp_province: None,
            api_success: false,
            api_error_message: Some(error_message),
            api_response_time_ms: response_time_ms,
            cached_at: None,    // Will be set by database
            last_used_at: None, // Will be set by database
            use_count: 1,
        }
    }

    /// Generate cache key for lookup
    pub fn cache_key(&self) -> String {
        format!(
            "{}-{}-{}",
            self.input_address,
            self.input_civic_number,
            self.input_civic_suffix.as_deref().unwrap_or("")
        )
    }

    /// Check if this cache entry is still fresh (within 30 days)
    pub fn is_fresh(&self) -> bool {
        if let Some(cached_at) = self.cached_at {
            let age = Utc::now().signed_duration_since(cached_at);
            age.num_days() < 30
        } else {
            false
        }
    }
}

/// Database representation of the cache entry (matches DB column names)
#[derive(Debug)]
#[cfg_attr(feature = "database", derive(sqlx::FromRow))]
pub struct DbCanadaPostCacheEntry {
    pub id: i32,
    pub uuid: String,
    pub input_address: String,
    pub input_postal_code: Option<String>,
    pub input_civic_number: i32,
    pub input_civic_suffix: Option<String>,
    pub cp_response_text: Option<String>,
    pub cp_response_description: Option<String>,
    pub is_valid_match: bool,
    pub cp_civic_number: Option<i32>,
    pub cp_civic_suffix: Option<String>,
    pub cp_postal_code: Option<String>,
    pub cp_municipality: Option<String>,
    pub cp_province: Option<String>,
    pub api_success: bool,
    pub api_error_message: Option<String>,
    pub api_response_time_ms: Option<i32>,
    pub cached_at: DateTime<Utc>,
    pub last_used_at: DateTime<Utc>,
    pub use_count: i32,
}

impl From<DbCanadaPostCacheEntry> for CanadaPostCacheEntry {
    fn from(db_entry: DbCanadaPostCacheEntry) -> Self {
        Self {
            id: Some(db_entry.id),
            uuid: Some(db_entry.uuid),
            input_address: db_entry.input_address,
            input_postal_code: db_entry.input_postal_code,
            input_civic_number: db_entry.input_civic_number,
            input_civic_suffix: db_entry.input_civic_suffix,
            cp_response_text: db_entry.cp_response_text,
            cp_response_description: db_entry.cp_response_description,
            is_valid_match: db_entry.is_valid_match,
            cp_civic_number: db_entry.cp_civic_number,
            cp_civic_suffix: db_entry.cp_civic_suffix,
            cp_postal_code: db_entry.cp_postal_code,
            cp_municipality: db_entry.cp_municipality,
            cp_province: db_entry.cp_province,
            api_success: db_entry.api_success,
            api_error_message: db_entry.api_error_message,
            api_response_time_ms: db_entry.api_response_time_ms,
            cached_at: Some(db_entry.cached_at),
            last_used_at: Some(db_entry.last_used_at),
            use_count: db_entry.use_count,
        }
    }
}
