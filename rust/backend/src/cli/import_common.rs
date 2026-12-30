//! Helpers shared by the import CLIs: database checks, truncation, line counting, progress bars

use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use sqlx::{PgExecutor, Pool, Postgres};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::time::Duration;

/// Test the database connection and verify tables exist
pub async fn test_database_connection(
    pool: &Pool<Postgres>,
    schema: &str,
    tables: &[&str],
) -> Result<()> {
    println!("Testing database connection...");
    match tokio::time::timeout(
        Duration::from_secs(5),
        sqlx::query("SELECT 1").execute(pool),
    )
    .await
    {
        Ok(result) => match result {
            Ok(_) => {
                println!("Database connection test successful");

                // Get database and schema information
                println!("Getting database connection details...");
                let db_info = sqlx::query_scalar::<_, String>(
                    "SELECT current_database() || '.' || current_schema()",
                )
                .fetch_optional(pool)
                .await;

                match db_info {
                    Ok(Some(info)) => println!("Connected to database.schema: {}", info),
                    Ok(None) => println!("Connected but couldn't determine database and schema"),
                    Err(e) => println!("Error getting database info: {}", e),
                }

                // Test all tables exist
                for table_name in tables {
                    println!("Testing if table {}.{} exists...", schema, table_name);
                    let query = format!(
                        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = '{}' AND table_name = '{}'",
                        schema, table_name
                    );

                    match tokio::time::timeout(
                        Duration::from_secs(5),
                        sqlx::query_scalar::<_, i64>(&query).fetch_one(pool),
                    )
                    .await
                    {
                        Ok(result) => match result {
                            Ok(count) => {
                                if count > 0 {
                                    println!("Table {}.{} exists", schema, table_name);
                                } else {
                                    let err =
                                        format!("Table {}.{} does not exist", schema, table_name);
                                    println!("{}", err.red());
                                    return Err(anyhow::anyhow!(err));
                                }
                            }
                            Err(e) => {
                                let err = format!(
                                    "Failed to check if table {}.{} exists: {}",
                                    schema, table_name, e
                                );
                                println!("{}", err.red());
                                return Err(anyhow::anyhow!(err));
                            }
                        },
                        Err(_) => {
                            let err = "Table existence check timed out after 5 seconds".to_string();
                            println!("{}", err.red());
                            return Err(anyhow::anyhow!(err));
                        }
                    }
                }
                Ok(())
            }
            Err(e) => {
                let err = format!("Database connection test failed: {}", e);
                println!("{}", err.red());
                Err(anyhow::anyhow!(err))
            }
        },
        Err(_) => {
            let err = "Database connection test timed out after 5 seconds".to_string();
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
    }
}

/// Truncate the specified tables
///
/// * `executor` - Transaction of the import, for the tables to keep their rows when it fails, or a pool
/// * `schema` - Schema of the tables
/// * `tables` - Names of the tables
pub async fn truncate_tables(
    executor: impl PgExecutor<'_>,
    schema: &str,
    tables: &[&str],
) -> Result<()> {
    println!(
        "{}",
        format!("Truncating {} tables as requested", tables.len()).red()
    );

    let mut query = "TRUNCATE TABLE ".to_string();
    for (i, table) in tables.iter().enumerate() {
        if i > 0 {
            query.push_str(", ");
        }
        query.push_str(&format!(
            "\"{}\".\"{}\"{}",
            schema,
            table,
            if i == tables.len() - 1 {
                " CASCADE"
            } else {
                ""
            }
        ));
    }

    // Print the actual SQL query for debugging
    println!("Executing SQL: {}", query);

    match tokio::time::timeout(
        Duration::from_secs(30),
        sqlx::query(&query).execute(executor),
    )
    .await
    {
        Ok(result) => match result {
            Ok(_) => {
                println!("Tables truncated successfully");
                Ok(())
            }
            Err(e) => {
                let err = format!("Failed to truncate tables: {}", e);
                println!("{}", err.red());
                Err(anyhow::anyhow!(err))
            }
        },
        Err(_) => {
            let err = "Truncate operation timed out after 30 seconds".to_string();
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
    }
}

/// Count the data lines of a CSV file, its header excluded
pub fn count_lines(file_path: &str) -> Result<u64> {
    let file = File::open(file_path).context("Failed to open file for line counting")?;
    let line_count = BufReader::new(file).lines().count() as u64;
    Ok(line_count.saturating_sub(1))
}

/// Create a progress bar
pub fn create_progress_bar(total_lines: u64, prefix: &str) -> ProgressBar {
    let pb = ProgressBar::new(total_lines);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{prefix:.bold} [{bar:40.cyan/blue}] {pos}/{len} ({percent}%) {eta} {msg}")
            .unwrap()
            .progress_chars("█▇▆▅▄▃▂▁  "),
    );
    pb.set_prefix(prefix.to_string());
    pb.enable_steady_tick(Duration::from_millis(100));
    pb
}

/// Format time in hours:minutes:seconds
pub fn format_time(seconds: f64) -> String {
    let hours = (seconds / 3600.0).floor();
    let minutes = ((seconds % 3600.0) / 60.0).floor();
    let secs = seconds % 60.0;

    format!(
        "{:02}:{:02}:{:02}",
        hours as u32, minutes as u32, secs as u32
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_count_lines() {
        let cases = [
            ("header only", "a;b\n", 0),
            ("two rows", "a;b\n1;2\n3;4\n", 2),
            ("empty", "", 0),
        ];
        for (name, contents, expected) in cases {
            let mut file = tempfile::NamedTempFile::new().unwrap();
            file.write_all(contents.as_bytes()).unwrap();
            assert_eq!(
                count_lines(file.path().to_str().unwrap()).unwrap(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn test_format_time() {
        for (seconds, expected) in [
            (0.0, "00:00:00"),
            (61.0, "00:01:01"),
            (3661.5, "01:01:01"),
            (86399.0, "23:59:59"),
        ] {
            assert_eq!(format_time(seconds), expected, "{seconds}");
        }
    }

    #[test]
    fn test_create_progress_bar() {
        let pb = create_progress_bar(100, "Test");
        assert_eq!(pb.length(), Some(100));
        assert_eq!(pb.prefix(), "Test");
    }
}
