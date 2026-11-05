use once_cell::sync::OnceCell;
use shared::config;

static MUNICIPALITIES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ODONYMS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ODONYM_COMPONENTS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ELEMENT_CODES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ELEMENT_CODE_VALUES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static POSTAL_CODES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static MRC_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADMINISTRATIVE_REGIONS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

pub fn get_municipalities_table() -> &'static str {
    MUNICIPALITIES_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_MUNICIPALITIES", "municipalities"))
}

pub fn get_odonyms_table() -> &'static str {
    ODONYMS_TABLE_NAME.get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_ODONYMS", "odonyms"))
}

pub fn get_odonym_components_table() -> &'static str {
    ODONYM_COMPONENTS_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "odonym_components")
    })
}

pub fn get_addresses_table() -> &'static str {
    ADDRESSES_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_ADDRESSES", "addresses"))
}

pub fn get_element_codes_table() -> &'static str {
    ELEMENT_CODES_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_ELEMENT_CODES", "element_codes"))
}

pub fn get_element_code_values_table() -> &'static str {
    ELEMENT_CODE_VALUES_TABLE_NAME.get_or_init(|| {
        config::get_env_value("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", "element_code_values")
    })
}

pub fn get_postal_codes_table() -> &'static str {
    POSTAL_CODES_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_POSTAL_CODES", "postal_codes"))
}

pub fn get_mrcs_table() -> &'static str {
    MRC_TABLE_NAME.get_or_init(|| config::get_env_value("DB_DGEQ_TABLE_MRCS", "mrcs"))
}

pub fn get_administrative_regions_table() -> &'static str {
    ADMINISTRATIVE_REGIONS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS",
            "administrative_regions",
        )
    })
}

pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_DGEQ_SCHEMA", "public"))
}

/// Get the full municipalities table name with schema prefix
pub fn get_full_municipalities_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_municipalities_table())
}

/// Get the full odonyms table name with schema prefix
pub fn get_full_odonyms_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_odonyms_table())
}

/// Get the full odonym components table name with schema prefix
pub fn get_full_odonym_components_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_odonym_components_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get the full element codes table name with schema prefix
pub fn get_full_element_codes_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_element_codes_table())
}

/// Get the full element code values table name with schema prefix
pub fn get_full_element_code_values_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_element_code_values_table()
    )
}

/// Get the full postal codes table name with schema prefix
pub fn get_full_postal_codes_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_postal_codes_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_mrcs_table())
}

/// Get the full administrative regions table name with schema prefix
pub fn get_full_administrative_regions_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        get_administrative_regions_table()
    )
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_street_names_view() -> String {
    format!(
        "\"{}\".\"dgeq_street_names_by_municipality_code\"",
        get_schema()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_get_table_names() {
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_municipalities = env::var("DB_DGEQ_TABLE_MUNICIPALITIES").ok();
        let original_odonyms = env::var("DB_DGEQ_TABLE_ODONYMS").ok();
        let original_odonym_components = env::var("DB_DGEQ_TABLE_ODONYM_COMPONENTS").ok();
        let original_addresses = env::var("DB_DGEQ_TABLE_ADDRESSES").ok();
        let original_element_codes = env::var("DB_DGEQ_TABLE_ELEMENT_CODES").ok();
        let original_element_code_values = env::var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES").ok();
        let original_postal_codes = env::var("DB_DGEQ_TABLE_POSTAL_CODES").ok();
        let original_mrcs = env::var("DB_DGEQ_TABLE_MRCS").ok();
        let original_administrative_regions = env::var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS").ok();

        // Set test env vars
        env::set_var("DB_DGEQ_TABLE_MUNICIPALITIES", "test_municipalities");
        env::set_var("DB_DGEQ_TABLE_ODONYMS", "test_odonyms");
        env::set_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "test_odonym_components");
        env::set_var("DB_DGEQ_TABLE_ADDRESSES", "test_addresses");
        env::set_var("DB_DGEQ_TABLE_ELEMENT_CODES", "test_element_codes");
        env::set_var(
            "DB_DGEQ_TABLE_ELEMENT_CODE_VALUES",
            "test_element_code_values",
        );
        env::set_var("DB_DGEQ_TABLE_POSTAL_CODES", "test_postal_codes");
        env::set_var("DB_DGEQ_TABLE_MRCS", "test_mrcs");
        env::set_var(
            "DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS",
            "test_administrative_regions",
        );

        // Test getting the table names
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_MUNICIPALITIES", "default"),
            "test_municipalities"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ODONYMS", "default"),
            "test_odonyms"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "default"),
            "test_odonym_components"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ADDRESSES", "default"),
            "test_addresses"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ELEMENT_CODES", "default"),
            "test_element_codes"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", "default"),
            "test_element_code_values"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_POSTAL_CODES", "default"),
            "test_postal_codes"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_MRCS", "default"),
            "test_mrcs"
        );
        assert_eq!(
            config::get_env_value("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS", "default"),
            "test_administrative_regions"
        );

        // Restore original env vars
        match original_municipalities {
            Some(val) => env::set_var("DB_DGEQ_TABLE_MUNICIPALITIES", val),
            None => env::remove_var("DB_DGEQ_TABLE_MUNICIPALITIES"),
        }
        match original_odonyms {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ODONYMS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ODONYMS"),
        }
        match original_odonym_components {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ODONYM_COMPONENTS"),
        }
        match original_addresses {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ADDRESSES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ADDRESSES"),
        }
        match original_element_codes {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ELEMENT_CODES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ELEMENT_CODES"),
        }
        match original_element_code_values {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", val),
            None => env::remove_var("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES"),
        }
        match original_postal_codes {
            Some(val) => env::set_var("DB_DGEQ_TABLE_POSTAL_CODES", val),
            None => env::remove_var("DB_DGEQ_TABLE_POSTAL_CODES"),
        }
        match original_mrcs {
            Some(val) => env::set_var("DB_DGEQ_TABLE_MRCS", val),
            None => env::remove_var("DB_DGEQ_TABLE_MRCS"),
        }
        match original_administrative_regions {
            Some(val) => env::set_var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS", val),
            None => env::remove_var("DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS"),
        }
    }

    #[test]
    fn test_get_schema() {
        let _env = crate::test_env::lock_env();
        // Backup existing env vars
        let original_schema = env::var("DB_DGEQ_SCHEMA").ok();

        // Set test env var
        env::set_var("DB_DGEQ_SCHEMA", "testschema");

        // Test getting the schema
        assert_eq!(
            config::get_env_value("DB_DGEQ_SCHEMA", "default"),
            "testschema"
        );

        // Restore original env var
        match original_schema {
            Some(val) => env::set_var("DB_DGEQ_SCHEMA", val),
            None => env::remove_var("DB_DGEQ_SCHEMA"),
        }
    }
}
