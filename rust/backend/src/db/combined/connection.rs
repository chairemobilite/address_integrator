use once_cell::sync::OnceCell;
use shared::config;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static DB_COMBINED_TABLE_STREETS: OnceCell<String> = OnceCell::new();
static DB_COMBINED_TABLE_STREET_VALIDATIONS: OnceCell<String> = OnceCell::new();
static DB_COMBINED_TABLE_STREETS_IGNORED: OnceCell<String> = OnceCell::new();
static DB_COMBINED_TABLE_ADDRESSES: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub async fn get_pool() -> Result<&'static Pool<Postgres>, sqlx::Error> {
    if let Some(pool) = DB_POOL.get() {
        return Ok(pool);
    }

    let host = config::get_env_value("DB_HOST", "localhost");
    let port = config::get_env_value("DB_PORT", "5432");
    let user = config::get_env_value("DB_USER", "postgres");
    let password = config::get_env_value("DB_PASSWORD", "postgres");
    let db_name = config::get_env_value("DB_NAME", "postgres");

    let database_url = format!(
        "postgres://{}:{}@{}:{}/{}",
        user, password, host, port, db_name
    );

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    Ok(DB_POOL.get_or_init(|| pool))
}

/// Get the combined streets table name from environment variables
pub fn get_combined_streets_table() -> &'static str {
    DB_COMBINED_TABLE_STREETS
        .get_or_init(|| config::get_env_value("DB_COMBINED_TABLE_STREETS", "combined_streets"))
}

/// Get the combined street validations table name from environment variables
pub fn get_combined_street_validations_table() -> &'static str {
    DB_COMBINED_TABLE_STREET_VALIDATIONS.get_or_init(|| {
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_VALIDATIONS",
            "combined_street_validations",
        )
    })
}

/// Get the ignored streets table name from environment variables
pub fn get_combined_streets_ignored_table() -> &'static str {
    DB_COMBINED_TABLE_STREETS_IGNORED.get_or_init(|| {
        config::get_env_value(
            "DB_COMBINED_TABLE_STREETS_IGNORED",
            "combined_streets_ignored",
        )
    })
}

/// Get the combined addresses table name from environment variables
pub fn get_combined_addresses_table() -> &'static str {
    DB_COMBINED_TABLE_ADDRESSES
        .get_or_init(|| config::get_env_value("DB_COMBINED_TABLE_ADDRESSES", "combined_addresses"))
}

/// Get the ignored streets table name from environment variables

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_COMBINED_SCHEMA", "public"))
}

/// Get the full combined streets table name with schema prefix
pub fn get_full_combined_streets_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_combined_streets_table())
}

pub fn get_full_combined_street_validations_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_street_validations_table()
    )
}

pub fn get_full_combined_streets_ignored_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_streets_ignored_table()
    )
}

/// Get the full table name of the source addresses and streets linked to combined streets
pub fn get_full_combined_street_source_links_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_SOURCE_LINKS",
            "combined_street_source_links"
        )
    )
}

/// Get the full table name of the decisions taken by hand on the source addresses not combined automatically
pub fn get_full_combined_address_decisions_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_ADDRESS_DECISIONS",
            "combined_address_decisions"
        )
    )
}

/// Get the full table name of the last street validation summary of each municipality
pub fn get_full_combined_street_validation_summaries_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES",
            "combined_street_validation_summaries"
        )
    )
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_addresses_view() -> String {
    format!("\"{}\".\"dgeq_addresses\"", get_schema())
}

pub fn get_full_pr_addresses_view() -> String {
    format!("\"{}\".\"pr_addresses\"", get_schema())
}

pub fn get_full_rqa_addresses_view() -> String {
    format!("\"{}\".\"rqa_addresses\"", get_schema())
}

pub fn get_full_osm_addresses_view() -> String {
    format!("\"{}\".\"osm_addresses\"", get_schema())
}

pub fn get_full_oda_addresses_view() -> String {
    format!("\"{}\".\"oda_addresses\"", get_schema())
}

pub fn get_full_combined_addresses_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_combined_addresses_table()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_get_table_names() {
        // Backup existing env vars
        let original_combined_streets = env::var("DB_COMBINED_TABLE_STREETS").ok();
        let original_combined_street_validations =
            env::var("DB_COMBINED_TABLE_STREET_VALIDATIONS").ok();
        let original_combined_streets_ignored = env::var("DB_COMBINED_TABLE_STREETS_IGNORED").ok();

        // Set test env vars
        env::set_var("DB_COMBINED_TABLE_STREETS", "test_combined_streets");
        env::set_var(
            "DB_COMBINED_TABLE_STREET_VALIDATIONS",
            "test_combined_street_validations",
        );
        env::set_var(
            "DB_COMBINED_TABLE_STREETS_IGNORED",
            "test_combined_streets_ignored",
        );

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_COMBINED_TABLE_STREETS", "default"),
            "test_combined_streets"
        );
        assert_eq!(
            config::get_env_value("DB_COMBINED_TABLE_STREET_VALIDATIONS", "default"),
            "test_combined_street_validations"
        );
        assert_eq!(
            config::get_env_value("DB_COMBINED_TABLE_STREETS_IGNORED", "default"),
            "test_combined_streets_ignored"
        );

        // Restore original env vars
        match original_combined_streets {
            Some(val) => env::set_var("DB_COMBINED_TABLE_STREETS", val),
            None => env::remove_var("DB_COMBINED_TABLE_STREETS"),
        }
        match original_combined_street_validations {
            Some(val) => env::set_var("DB_COMBINED_TABLE_STREET_VALIDATIONS", val),
            None => env::remove_var("DB_COMBINED_TABLE_STREET_VALIDATIONS"),
        }
        match original_combined_streets_ignored {
            Some(val) => env::set_var("DB_COMBINED_TABLE_STREETS_IGNORED", val),
            None => env::remove_var("DB_COMBINED_TABLE_STREETS_IGNORED"),
        }
    }

    #[test]
    fn test_get_schema() {
        // Backup existing env vars
        let original_schema = env::var("DB_COMBINED_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_COMBINED_SCHEMA", "testschema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_COMBINED_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_COMBINED_SCHEMA", val),
            None => env::remove_var("DB_COMBINED_SCHEMA"),
        }
    }
}
