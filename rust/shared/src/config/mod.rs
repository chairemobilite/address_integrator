use dotenv::from_path;
use once_cell::sync::Lazy;
use std::env;
use std::path::PathBuf;
use std::sync::Once;

static INIT: Once = Once::new();

// Street names, Canada Post and RQRR settings, re-exported so that `config::NAME` keeps working
mod canada_post;
mod rqrr;
mod street_names;

pub use canada_post::*;
pub use rqrr::*;
pub use street_names::*;

/// Loads configuration from ../.env into environment variables
/// This is called automatically when using get_env_value()
pub fn init() {
    INIT.call_once(|| {
        // Load from ../.env file
        let env_path = get_env_path();
        if let Err(e) = from_path(&env_path) {
            eprintln!(
                "Warning: Failed to load .env file from {:?}: {}",
                env_path, e
            );
        }
    });

    // This function can be used to initialize any global configuration
    // For now, it just ensures the lazy static is initialized
    Lazy::force(&LATIN_TO_ASCII_MAP);
}

/// Gets the path to the .env file
fn get_env_path() -> PathBuf {
    // For tests - use ENV_PATH if provided
    if let Ok(test_path) = env::var("ENV_PATH") {
        return PathBuf::from(test_path);
    }

    // Walk up the directory tree to find the .env file or workspace root
    match env::current_dir() {
        Ok(mut dir) => {
            // Look for .env file in current directory and parent directories
            loop {
                let env_path = dir.join(".env");

                if env_path.exists() {
                    return env_path;
                }

                // Also check for workspace indicators (package.json, Cargo.toml at root)
                let workspace_indicators = [dir.join("package.json"), dir.join("Cargo.toml")];

                for indicator in &workspace_indicators {
                    if indicator.exists() {
                        let potential_env = dir.join(".env");
                        if potential_env.exists() {
                            return potential_env;
                        }
                    }
                }

                // Try to go up one level
                match dir.parent() {
                    Some(parent) => {
                        dir = parent.to_path_buf();
                    }
                    None => {
                        break;
                    }
                }
            }

            // Fallback: try the original logic
            let original_current_dir = env::current_dir().unwrap();
            let parent_dir = original_current_dir
                .parent()
                .unwrap_or(&original_current_dir);
            parent_dir.join(".env")
        }
        Err(_) => PathBuf::from("../.env"),
    }
}

/// Variables read only from their `TEST_<key>` in test mode: with the regular key, the tests would write
/// in the production database
const TEST_ONLY_KEYS: [&str; 1] = ["DB_NAME"];

/// Gets a value from environment variables with a default fallback
/// Initializes config if not already done
/// Automatically handles test mode: if TEST_MODE=true, tries TEST_<key> first, then <key>, then default
///
/// # Panics
///
/// In test mode, when `TEST_<key>` is missing for a key of `TEST_ONLY_KEYS`
pub fn get_env_value(key: &str, default: &str) -> String {
    // Initialize config if not already done
    init();

    // Check if we're in test mode (avoid recursion by checking directly)
    let test_mode = match env::var("TEST_MODE") {
        Ok(value) => value.to_lowercase() == "true",
        Err(_) => false,
    };

    if test_mode {
        // Try TEST_<key> first
        let test_key = format!("TEST_{}", key);
        match env::var(&test_key) {
            Ok(value) => value,
            Err(_) => {
                assert!(
                    !TEST_ONLY_KEYS.contains(&key),
                    "TEST_MODE is true but {test_key} is not set: {key} is not used instead"
                );
                // Fall back to regular key
                match env::var(key) {
                    Ok(value) => value,
                    Err(_) => default.to_string(),
                }
            }
        }
    } else {
        // Normal mode - use regular key
        match env::var(key) {
            Ok(value) => value,
            Err(_) => default.to_string(),
        }
    }
}

/// Checks if the application is running in test mode
/// Returns true if TEST_MODE environment variable is set to "true"
pub fn is_test_mode() -> bool {
    // Initialize config if not already done
    init();

    // Check directly to avoid recursion with get_env_value
    match env::var("TEST_MODE") {
        Ok(value) => value.to_lowercase() == "true",
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Environment variables are global to the process and tests run in parallel, so the tests
    /// changing them must hold this lock
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_env() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn test_get_env_value() {
        let _env = lock_env();
        // Backup existing value
        let original_value = env::var("TEST_CONFIG_KEY").ok();

        // Set a value
        env::set_var("TEST_CONFIG_KEY", "test_value");

        // Test getting value
        assert_eq!(get_env_value("TEST_CONFIG_KEY", "default"), "test_value");

        // Test getting default value for missing key
        assert_eq!(get_env_value("MISSING_KEY", "default"), "default");

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_CONFIG_KEY", val),
            None => env::remove_var("TEST_CONFIG_KEY"),
        }
    }

    #[test]
    fn test_get_env_value_in_test_mode() {
        let _env = lock_env();
        const KEYS: [&str; 5] = [
            "TEST_MODE",
            "DB_NAME",
            "TEST_DB_NAME",
            "TEST_CONFIG_KEY",
            "TEST_TEST_CONFIG_KEY",
        ];
        let originals = KEYS.map(|key| env::var(key).ok());
        env::set_var("TEST_MODE", "true");
        env::set_var("DB_NAME", "production");
        env::set_var("TEST_CONFIG_KEY", "regular");
        env::remove_var("TEST_TEST_CONFIG_KEY");

        env::set_var("TEST_DB_NAME", "tests");
        let test_db_name = get_env_value("DB_NAME", "default");
        env::remove_var("TEST_DB_NAME");
        let without_test_db_name = std::panic::catch_unwind(|| get_env_value("DB_NAME", "default"));
        let other_key = get_env_value("TEST_CONFIG_KEY", "default");

        for (key, original) in KEYS.iter().zip(originals) {
            match original {
                Some(value) => env::set_var(key, value),
                None => env::remove_var(key),
            }
        }
        assert_eq!(test_db_name, "tests");
        assert!(
            without_test_db_name.is_err(),
            "DB_NAME must not be read in test mode"
        );
        assert_eq!(
            other_key, "regular",
            "other keys fall back to their regular key"
        );
    }

    #[test]
    fn test_env_file_loading() {
        let _env = lock_env();
        // Generate a unique test ID
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let test_id = format!("{}_{}", timestamp, counter);

        // Create a temporary .env file
        let test_env_name = format!(".env.test_{}", test_id);
        let env_file_path = std::path::Path::new(&test_env_name);

        // Create test env content
        let env_content = "TEST_ENV_KEY=env_value\n";

        // Write content to file
        fs::write(env_file_path, env_content).unwrap();

        // Backup existing value
        let original_value = env::var("TEST_ENV_KEY").ok();
        env::remove_var("TEST_ENV_KEY");

        // Set up test environment
        env::set_var("ENV_PATH", env_file_path.to_str().unwrap());

        // Load the env file directly for testing
        let _ = from_path(env_file_path);

        // Test the value
        assert_eq!(env::var("TEST_ENV_KEY").unwrap_or_default(), "env_value");

        // Clean up
        fs::remove_file(env_file_path).unwrap();
        env::remove_var("ENV_PATH");

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_ENV_KEY", val),
            None => env::remove_var("TEST_ENV_KEY"),
        }
    }

    #[test]
    fn test_environment_priority() {
        let _env = lock_env();
        // Generate a unique test ID
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let test_id = format!("{}_{}", timestamp, counter);

        // Create a temporary .env file
        let test_env_name = format!(".env.test_priority_{}", test_id);
        let env_file_path = std::path::Path::new(&test_env_name);

        // Create test env content
        let env_content = "TEST_PRIORITY_VAR=env_file_value\n";

        // Write content to file
        fs::write(env_file_path, env_content).unwrap();

        // Backup existing value
        let original_value = env::var("TEST_PRIORITY_VAR").ok();

        // Set environment variable directly (should take priority)
        env::set_var("TEST_PRIORITY_VAR", "env_value");

        // Load the env file directly for testing
        let _ = from_path(env_file_path);

        // Verify the environment variable value takes priority
        assert_eq!(env::var("TEST_PRIORITY_VAR").unwrap(), "env_value");

        // Clean up
        fs::remove_file(env_file_path).unwrap();

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_PRIORITY_VAR", val),
            None => env::remove_var("TEST_PRIORITY_VAR"),
        }
    }

    #[test]
    fn test_is_test_mode() {
        let _env = lock_env();
        // Backup existing values
        let original_value = env::var("TEST_MODE").ok();
        let original_env_path = env::var("ENV_PATH").ok();

        // Remove TEST_MODE first to ensure it's not set
        env::remove_var("TEST_MODE");

        // Remove ENV_PATH to prevent .env file from being loaded
        env::remove_var("ENV_PATH");

        // Force init() to run now (if it hasn't already) by calling it directly
        // This ensures that if init() hasn't been called yet, it won't find a .env file
        // because ENV_PATH is removed. If init() was already called, call_once() prevents
        // it from running again, so it won't reload the .env file.
        init();

        // Remove TEST_MODE again in case init() just loaded it from .env file
        // (This can happen if init() was called for the first time just above)
        env::remove_var("TEST_MODE");

        // Test default (false) - TEST_MODE not set
        // Since init() uses call_once(), it won't run again, so TEST_MODE stays removed
        assert!(!is_test_mode());

        // Test true
        env::set_var("TEST_MODE", "true");
        assert!(is_test_mode());

        // Test TRUE (case insensitive)
        env::set_var("TEST_MODE", "TRUE");
        assert!(is_test_mode());

        // Test false
        env::set_var("TEST_MODE", "false");
        assert!(!is_test_mode());

        // Test other values (should be false)
        env::set_var("TEST_MODE", "1");
        assert!(!is_test_mode());

        // Restore original values
        match original_value {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
        match original_env_path {
            Some(val) => env::set_var("ENV_PATH", val),
            None => env::remove_var("ENV_PATH"),
        }
    }

    #[test]
    fn test_get_env_value_with_test_mode() {
        let _env = lock_env();
        // Use unique variable names to avoid conflicts with .env file
        let test_key = "TEST_CONFIG_UNIQUE_VAR";
        let regular_key = "CONFIG_UNIQUE_VAR";

        // Backup existing values
        let original_test_mode = env::var("TEST_MODE").ok();
        let original_regular = env::var(regular_key).ok();
        let original_test = env::var(test_key).ok();

        // Test normal mode (TEST_MODE not set)
        env::remove_var("TEST_MODE");
        env::set_var(regular_key, "production_value");
        env::set_var(test_key, "test_value");

        assert_eq!(get_env_value(regular_key, "default"), "production_value");

        // Test test mode - should prefer TEST_ prefix
        env::set_var("TEST_MODE", "true");
        assert_eq!(get_env_value(regular_key, "default"), "test_value");

        // Test test mode with no TEST_ prefix - should fall back to regular variable
        env::remove_var(test_key);
        assert_eq!(get_env_value(regular_key, "default"), "production_value");

        // Test test mode with neither variable - should use default
        env::remove_var(regular_key);
        assert_eq!(get_env_value(regular_key, "default"), "default");

        // Test normal mode with default
        env::set_var("TEST_MODE", "false");
        assert_eq!(get_env_value(regular_key, "default"), "default");

        // Restore original values
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
        match original_regular {
            Some(val) => env::set_var(regular_key, val),
            None => env::remove_var(regular_key),
        }
        match original_test {
            Some(val) => env::set_var(test_key, val),
            None => env::remove_var(test_key),
        }
    }
}
