use once_cell::sync::OnceCell;
use shared::config::{get_env_value, is_test_mode};

use crate::db::env_names::qualified_table;

env_names! {
    /// Get the database schema of the local property registry from environment variables
    get_local_schema = ("DB_PROPERTY_REGISTRY_SCHEMA", "property_registry");
    /// Get the main property registry table name from environment variables
    get_property_registry_table = ("DB_PROPERTY_REGISTRY_TABLE", "property_registry");
    /// Get the addresses table name from environment variables
    get_addresses_table = ("DB_PROPERTY_REGISTRY_TABLE_ADDRESSES", "property_registry_addresses");
}

/// Suffix of the schema of the property registry of another server, and of the views of other schemas reading it,
/// created next to the local ones by `yarn link:propertyRegistry` (see `propertyRegistry/remote.sh`)
const REMOTE_SUFFIX: &str = "_remote";

/// Suffix of the property registry read and of the views reading it: `REMOTE_SUFFIX` when
/// `DB_PROPERTY_REGISTRY_REMOTE` is `true` (the property registry of another server), else none
pub fn remote_suffix() -> &'static str {
    static SUFFIX: OnceCell<&'static str> = OnceCell::new();
    SUFFIX.get_or_init(|| {
        suffix(
            &get_env_value("DB_PROPERTY_REGISTRY_REMOTE", "false"),
            is_test_mode(),
        )
    })
}

/// Suffix of a value of `DB_PROPERTY_REGISTRY_REMOTE`: `REMOTE_SUFFIX` for `true` only, and never in test mode:
/// the property registry of another server is linked in the development database only (see
/// `propertyRegistry/remote.sh`), and the tests write their units in the property registry
fn suffix(remote: &str, test_mode: bool) -> &'static str {
    if remote == "true" && !test_mode {
        REMOTE_SUFFIX
    } else {
        ""
    }
}

/// Whether the property registry read is the reference one of the Chaire Mobilité, where the points of the units
/// are corrected (`DB_PROPERTY_REGISTRY_IS_REFERENCE` is `true`), rather than a copy of it: the point of a unit
/// moved by hand is then saved in it (see `move_pr_address`). False by default, so that nothing is written in a
/// property registry by mistake.
pub fn is_reference() -> bool {
    static REFERENCE: OnceCell<bool> = OnceCell::new();
    *REFERENCE.get_or_init(|| get_env_value("DB_PROPERTY_REGISTRY_IS_REFERENCE", "false") == "true")
}

/// Get the database schema of the property registry read: the local one, or the one of another server (see
/// `remote_suffix`)
pub fn get_schema() -> &'static str {
    static SCHEMA: OnceCell<String> = OnceCell::new();
    SCHEMA.get_or_init(|| format!("{}{}", get_local_schema(), remote_suffix()))
}

/// Get the full property registry table name with schema prefix
pub fn get_full_property_registry_table() -> String {
    qualified_table(get_schema(), get_property_registry_table())
}

/// Get the full addresses table name with schema prefix
pub fn get_full_addresses_table() -> String {
    qualified_table(get_schema(), get_addresses_table())
}

/// Get full view names with schema prefix (view names are fixed by migrations)
pub fn get_full_pr_street_names_view() -> String {
    qualified_table(get_schema(), "pr_street_names_by_municipality_code")
}

/// Get the full name of the view of the property registry units used by the address validation (see the
/// `createUsedUnitsView` migration), the others being considered missing from the property registry
pub fn get_full_pr_used_units_view() -> String {
    qualified_table(get_schema(), "pr_used_units")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_suffix() {
        // (value of the variable, test mode, expected suffix)
        let cases = [
            ("true", false, REMOTE_SUFFIX),
            ("true", true, ""),
            ("false", false, ""),
            ("", false, ""),
            ("yes", false, ""),
        ];
        for (remote, test_mode, expected) in cases {
            assert_eq!(suffix(remote, test_mode), expected, "{remote} {test_mode}");
        }
    }
}
