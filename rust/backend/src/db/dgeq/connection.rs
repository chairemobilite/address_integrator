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

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_addresses_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_mrcs_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_street_names_view() -> String {
    format!(
        "\"{}\".\"dgeq_street_names_by_municipality_code\"",
        get_schema()
    )
}
