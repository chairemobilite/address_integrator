use crate::db::env_names::qualified_table;

env_names! {
    /// Name of the municipalities table
    get_municipalities_table = ("DB_DGEQ_TABLE_MUNICIPALITIES", "municipalities");
    /// Name of the odonyms table
    get_odonyms_table = ("DB_DGEQ_TABLE_ODONYMS", "odonyms");
    /// Name of the odonym components table
    get_odonym_components_table = ("DB_DGEQ_TABLE_ODONYM_COMPONENTS", "odonym_components");
    /// Name of the addresses table
    get_addresses_table = ("DB_DGEQ_TABLE_ADDRESSES", "addresses");
    /// Name of the element codes table
    get_element_codes_table = ("DB_DGEQ_TABLE_ELEMENT_CODES", "element_codes");
    /// Name of the element code values table
    get_element_code_values_table = ("DB_DGEQ_TABLE_ELEMENT_CODE_VALUES", "element_code_values");
    /// Name of the postal codes table
    get_postal_codes_table = ("DB_DGEQ_TABLE_POSTAL_CODES", "postal_codes");
    /// Name of the MRCs table
    get_mrcs_table = ("DB_DGEQ_TABLE_MRCS", "mrcs");
    /// Name of the administrative regions table
    get_administrative_regions_table = (
        "DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS",
        "administrative_regions"
    );
    /// Schema of the DGEQ tables
    get_schema = ("DB_DGEQ_SCHEMA", "public");
}

/// Get the full municipalities table name with schema prefix
pub fn get_full_municipalities_table() -> String {
    qualified_table(get_schema(), get_municipalities_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Get the full element code values table name with schema prefix
pub fn get_full_element_code_values_table() -> String {
    qualified_table(get_schema(), get_element_code_values_table())
}

/// Get the full postal codes table name with schema prefix
pub fn get_full_postal_codes_table() -> String {
    qualified_table(get_schema(), get_postal_codes_table())
}

/// Get the full MRCs table name with schema prefix
pub fn get_full_mrcs_table() -> String {
    qualified_table(get_schema(), get_mrcs_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_dgeq_street_names_view() -> String {
    qualified_table(get_schema(), "dgeq_street_names_by_municipality_code")
}
