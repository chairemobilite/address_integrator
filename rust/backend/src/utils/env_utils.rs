use serde_json::Value;
use std::env;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// Reads environment variables from .env.json file
/// Searches in current directory, parent directory, and two levels up
pub fn read_env_json() -> Result<Value, Box<dyn std::error::Error>> {
    // For testing: If ENV_JSON_PATH is set, use that specific file path
    if let Ok(test_path) = env::var("ENV_JSON_PATH") {
        println!("Using test JSON file: {}", test_path);
        let file = File::open(&test_path)?;
        let reader = BufReader::new(file);
        let json: Value = serde_json::from_reader(reader)?;
        return Ok(json);
    }

    // Try to find the .env.json file - first look in the current directory,
    // then check the parent directory (the root directory)
    let current_dir = env::current_dir()?;
    println!("Current directory: {:?}", current_dir);

    let mut potential_paths = vec![
        current_dir.join(".env.json"),
        current_dir
            .parent()
            .map(|p| p.join(".env.json"))
            .unwrap_or_else(|| Path::new(".env.json").to_path_buf()),
    ];

    // Try two levels up for rust/backend case
    if let Some(parent) = current_dir.parent() {
        if let Some(grandparent) = parent.parent() {
            potential_paths.push(grandparent.join(".env.json"));
        }
    }

    // Try each path
    let mut found_path = None;
    for path in &potential_paths {
        println!("Checking for .env.json at: {:?}", path);
        if path.exists() {
            found_path = Some(path.clone());
            println!("Found .env.json at: {:?}", path);
            break;
        }
    }

    let env_file_path = found_path.ok_or_else(|| {
        let paths_str = potential_paths
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!("Could not find .env.json in any of: {}", paths_str)
    })?;

    // Open the file
    let file = File::open(env_file_path)?;
    let reader = BufReader::new(file);

    // Parse the JSON
    let json: Value = serde_json::from_reader(reader)?;
    Ok(json)
}

/// Gets a specific value from the environment or .env.json
pub fn get_env_value(key: &str, default: &str) -> String {
    // First try environment variable
    if let Ok(value) = env::var(key) {
        return value;
    }

    // Then try .env.json
    match read_env_json() {
        Ok(json) => {
            if let Some(value) = json[key].as_str() {
                return value.to_string();
            }
        }
        Err(e) => {
            eprintln!("Warning: Could not read .env.json: {}", e);
        }
    }

    // Fall back to default
    default.to_string()
}
