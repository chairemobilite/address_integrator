use dotenv::from_path;
use std::env;
use std::path::PathBuf;
use std::sync::Once;

static INIT: Once = Once::new();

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

/// Gets a value from environment variables with a default fallback
/// Initializes config if not already done
pub fn get_env_value(key: &str, default: &str) -> String {
    // Initialize config if not already done
    init();

    // Get from environment
    match env::var(key) {
        Ok(value) => value,
        Err(_) => default.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_get_env_value() {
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
    fn test_env_file_loading() {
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
}
