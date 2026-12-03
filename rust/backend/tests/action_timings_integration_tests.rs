mod common;

// Durations of the actions timed by hand in the validation UI. The test timings are deleted before and after.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test action_timings_integration_tests

use backend::db::combined::action_timings::save_action_timing;
use backend::db::combined::connection::get_full_combined_action_timings_table;
use sqlx::{Pool, Postgres};

/// Type of action of the test timings, not one of the UI
const ACTION: &str = "test_action";

/// Delete the test timings
async fn cleanup(pool: &Pool<Postgres>) {
    sqlx::query(&format!(
        "DELETE FROM {} WHERE action = $1",
        get_full_combined_action_timings_table()
    ))
    .bind(ACTION)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn test_save_action_timing() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    // (description, action, duration in seconds, count, saved)
    let cases = [
        ("valid timing", ACTION, 125, 1, true),
        ("several items", ACTION, 125, 3, true),
        ("zero second", ACTION, 0, 1, true),
        ("negative duration", ACTION, -1, 1, false),
        ("blank action", " ", 125, 1, false),
        ("zero item", ACTION, 125, 0, false),
        ("negative count", ACTION, 125, -1, false),
    ];
    for (description, action, duration_seconds, item_count, saved) in cases {
        cleanup(&pool).await;
        let result = save_action_timing(action, duration_seconds, item_count).await;
        let rows: Vec<(String, i32, i32)> = sqlx::query_as(&format!(
            "SELECT action, duration_seconds, item_count FROM {} WHERE action IN ($1, $2)",
            get_full_combined_action_timings_table()
        ))
        .bind(ACTION)
        .bind(action)
        .fetch_all(&pool)
        .await
        .unwrap();
        cleanup(&pool).await;
        assert_eq!(result.is_ok(), saved, "{description}");
        let expected = if saved {
            vec![(action.to_string(), duration_seconds, item_count)]
        } else {
            vec![]
        };
        assert_eq!(rows, expected, "{description}");
    }
}
