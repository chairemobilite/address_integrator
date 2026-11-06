use once_cell::sync::OnceCell;
use shared::config;

static MUNICIPALITIES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static MRCS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ARRONDISSEMENTS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();

/// Get the database schema from environment variables
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_QUEBEC_MUNICIPALITIES_SCHEMA", "public"))
}

/// Get the municipalities table name from environment variables
pub fn get_municipalities_table() -> &'static str {
    MUNICIPALITIES_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES",
            "quebec_municipalities",
        )
    })
}

/// Get the MRCs table name from environment variables
pub fn get_mrcs_table() -> &'static str {
    MRCS_TABLE_NAME
        .get_or_init(|| config::get_env_value("DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS", "quebec_mrcs"))
}

/// Get the boroughs table name from environment variables
pub fn get_boroughs_table() -> &'static str {
    ARRONDISSEMENTS_TABLE_NAME.get_or_init(|| {
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS",
            "quebec_arrondissements",
        )
    })
}

/// Get the full table name, with schema prefix, of the bilingual territories (article 29.1 of the Charte de la
/// langue française)
pub fn get_full_bilingual_territories_table() -> String {
    format!(
        "\"{}\".\"{}\"",
        get_schema(),
        config::get_env_value(
            "DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES",
            "territoires_bilingues"
        )
    )
}

/// Get the full municipalities table name with schema prefix
pub fn get_full_municipalities_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_municipalities_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_mrcs_table())
}

/// Get the full boroughs table name with schema prefix
pub fn get_full_boroughs_table() -> String {
    format!("\"{}\".\"{}\"", get_schema(), get_boroughs_table())
}
