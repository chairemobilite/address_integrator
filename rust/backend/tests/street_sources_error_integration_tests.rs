#[macro_use]
mod common;

// A source which cannot be read stops the loading of the streets of a municipality: without its streets, every
// street of the other sources would be seen as absent from it. The DGEQ schema is a missing one for this test
// binary, the names of the schemas being read once from the environment.
// Run with:
// RUN_INTEGRATION_TESTS=true cargo test --test street_sources_error_integration_tests

use backend::cli::street_validation::data_fetcher::fetch_all_streets_from_sources;

const MUNICIPALITY_CODE: i32 = 98784;

#[tokio::test]
async fn test_fetch_all_streets_from_sources_with_an_unreadable_source() {
    skip_if_no_integration_tests!();
    std::env::set_var("TEST_DB_DGEQ_SCHEMA", "missing_schema");
    let error = fetch_all_streets_from_sources(MUNICIPALITY_CODE)
        .await
        .err()
        .map(|error| format!("{error:#}"));
    assert_eq!(
        error
            .as_deref()
            .map(|error| error.contains("missing_schema")),
        Some(true),
        "{error:?}"
    );
}
