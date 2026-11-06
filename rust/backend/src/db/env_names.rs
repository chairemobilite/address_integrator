//! Names of the schemas and tables of the sources, read once from the environment

/// Define functions returning a name read once from an environment variable, with its default when
/// the variable is not set (see [`shared::config::get_env_value`], which honours `TEST_MODE`)
///
/// ```ignore
/// env_names! {
///     /// Schema of the RQRR tables
///     get_schema = ("DB_RQRR_SCHEMA", "rqrr_2026");
/// }
/// ```
macro_rules! env_names {
    ($($(#[$doc:meta])* $name:ident = ($key:literal, $default:literal $(,)?);)*) => {
        $(
            $(#[$doc])*
            pub fn $name() -> &'static str {
                static NAME: ::once_cell::sync::OnceCell<String> =
                    ::once_cell::sync::OnceCell::new();
                NAME.get_or_init(|| ::shared::config::get_env_value($key, $default))
            }
        )*
    };
}

/// Schema-qualified name of a table or view, both quoted
///
/// * `schema` - Schema of the table
/// * `table` - Name of the table or view
pub fn qualified_table(schema: &str, table: &str) -> String {
    format!("\"{}\".\"{}\"", schema, table)
}

#[cfg(test)]
mod tests {
    use super::qualified_table;
    use crate::test_env::lock_env;

    env_names! {
        /// Set by the test
        get_set_name = ("ENV_NAMES_TEST_SET", "default_set");
        /// Never set
        get_unset_name = ("ENV_NAMES_TEST_UNSET", "default_unset");
    }

    #[test]
    fn test_env_names() {
        let _lock = lock_env();
        std::env::set_var("ENV_NAMES_TEST_SET", "from_env");
        // (name, expected): the first read is kept, even after the variable changes
        let cases = [
            (get_set_name(), "from_env"),
            (get_unset_name(), "default_unset"),
        ];
        std::env::set_var("ENV_NAMES_TEST_SET", "changed");
        for (name, expected) in cases {
            assert_eq!(name, expected);
        }
        assert_eq!(get_set_name(), "from_env");
        std::env::remove_var("ENV_NAMES_TEST_SET");
    }

    #[test]
    fn test_qualified_table() {
        assert_eq!(
            qualified_table("rqa_2026", "addresses"),
            "\"rqa_2026\".\"addresses\""
        );
    }
}
