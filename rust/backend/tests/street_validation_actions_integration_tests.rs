mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses its own municipality code, deleted with its combined streets and validations
// before and after the test:
// - test_keep_and_future_actions: 98711 (keep), 98712 (future)
// - test_replace_creates_and_keeps_the_target: 98713
// - test_add_alternate_to_an_existing_street: 98714
// - test_edit_action: 98715
// - test_ignore_actions: 98716, and a global ignore of a street name only used by this test
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test street_validation_actions_integration_tests

use std::collections::HashMap;

use backend::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, save_ignored_street, CombinedStreetGroup,
};
use backend::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use backend::cli::street_validation::service::{LinkKind, ValidationData};
use backend::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use backend::db::combined::street_status_queries::remove_ignore_status;
use backend::db::combined::streets_crud::get_combined_streets_by_municipality;
use backend::db::combined::validations_queries::get_validations_by_old_normalized_by_municipality;
use backend::utils::street_names::parse_street;
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::CombinedStreet;
use sqlx::{Pool, Postgres};

/// Parsed street names of the session, by source then normalized name, from `(source, name)`
fn parsed_streets(
    municipality_code: i32,
    streets: &[(&str, &str)],
) -> AllParsedStreetsByDataSource {
    let mut parsed = AllParsedStreetsByDataSource::new();
    for (source, name) in streets {
        let street = parse_street(name, municipality_code).unwrap();
        parsed
            .entry(source.to_string())
            .or_default()
            .insert(street.normalized.clone(), street);
    }
    parsed
}

/// Normalized name of a street name
fn normalized(name: &str, municipality_code: i32) -> String {
    parse_street(name, municipality_code).unwrap().normalized
}

/// Delete the test municipality with its combined streets and validations, then create it
async fn reset_municipality(pool: &Pool<Postgres>, municipality_code: i32) {
    delete_municipality(pool, municipality_code).await;
    common::ensure_test_municipality_exists(pool, municipality_code)
        .await
        .expect("Failed to create the test municipality");
}

/// Delete the test municipality, after its validations and combined streets (the combined streets
/// restrict the deletion of their municipality)
async fn delete_municipality(pool: &Pool<Postgres>, municipality_code: i32) {
    let tables = [
        get_full_combined_street_validations_table(),
        get_full_combined_streets_table(),
    ];
    for table in tables {
        sqlx::query(&format!("DELETE FROM {table} WHERE municipality_code = $1"))
            .bind(municipality_code)
            .execute(pool)
            .await
            .expect("Failed to delete the test combined data");
    }
    sqlx::query(&format!(
        "DELETE FROM {} WHERE code_int = $1",
        backend::db::quebec_municipalities::connection::get_full_municipalities_table()
    ))
    .bind(municipality_code)
    .execute(pool)
    .await
    .expect("Failed to delete the test municipality");
}

/// Combined streets of the municipality, by normalized name
async fn combined_streets(municipality_code: i32) -> HashMap<String, CombinedStreet> {
    get_combined_streets_by_municipality(municipality_code)
        .await
        .unwrap()
        .into_iter()
        .map(|street| (street.normalized.clone(), street))
        .collect()
}

/// Validations of the municipality, by old normalized name
async fn validations(municipality_code: i32) -> HashMap<String, Vec<CombinedStreetValidation>> {
    get_validations_by_old_normalized_by_municipality(municipality_code)
        .await
        .unwrap()
}

async fn group(municipality_code: i32) -> CombinedStreetGroup {
    get_combined_group_for_municipality(municipality_code)
        .await
        .unwrap()
}

/// Save the "keep" or "future" action of the street, on its own combined street
async fn save_own_street(
    data: &ValidationData<'_>,
    action: &str,
    normalized: &str,
) -> anyhow::Result<i32> {
    match action {
        "keep" => data.keep(normalized).await,
        _ => data.future(normalized).await,
    }
}

#[tokio::test]
async fn test_keep_and_future_actions() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;

    // (municipality code, action, expected action name)
    let cases = [(98711, "keep"), (98712, "future")];
    for (code, action) in cases {
        reset_municipality(&pool, code).await;
        let pins = normalized("Rue des Pins", code);
        let parsed = parsed_streets(
            code,
            &[
                ("Property Registry", "Rue des Pins"),
                ("OpenStreetMap", "Rue des Pins"),
            ],
        );
        let streets = AllStreetsByDataSource::default();

        // First save: the combined street is created from the sources
        let empty_group = CombinedStreetGroup::new(code);
        let data = ValidationData {
            municipality_code: code,
            existing_data: &empty_group,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        let id = save_own_street(&data, action, &pins).await.unwrap();

        // Second save with the reloaded group: same combined street, validation updated in place
        let reloaded = group(code).await;
        let data = ValidationData {
            existing_data: &reloaded,
            ..data
        };
        let second_id = save_own_street(&data, action, &pins).await.unwrap();

        let combined = combined_streets(code).await;
        let validations = validations(code).await;
        delete_municipality(&pool, code).await;

        assert_eq!(second_id, id, "{action}");
        assert_eq!(combined.len(), 1, "{action}");
        let street = &combined[&pins];
        assert_eq!(street.id, Some(id), "{action}");
        assert!(
            street.is_in_pr && street.is_in_osm && !street.is_in_rqa,
            "{action}"
        );
        let pins_validations = &validations[&pins];
        assert_eq!(pins_validations.len(), 1, "{action}");
        assert_eq!(pins_validations[0].action, action);
        assert_eq!(pins_validations[0].combined_street_id, Some(id), "{action}");
        assert!(pins_validations[0].related_to_pr && pins_validations[0].related_to_osm);
    }
    pool.close().await;
}

#[tokio::test]
async fn test_replace_creates_and_keeps_the_target() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98713;
    reset_municipality(&pool, code).await;

    let wrong = normalized("Rue des Pin", code);
    let target = normalized("Rue des Pins", code);
    let parsed = parsed_streets(
        code,
        &[
            ("OpenStreetMap", "Rue des Pin"),
            ("Property Registry", "Rue des Pins"),
        ],
    );
    let streets = AllStreetsByDataSource::default();
    let empty_group = CombinedStreetGroup::new(code);
    let data = ValidationData {
        municipality_code: code,
        existing_data: &empty_group,
        all_streets_by_data_source: &streets,
        all_parsed_streets_by_data_source: &parsed,
    };

    let target_id = data
        .link(&wrong, &target, LinkKind::Replace, Some((90, 85)), false)
        .await
        .unwrap();

    let combined = combined_streets(code).await;
    let validations = validations(code).await;
    delete_municipality(&pool, code).await;
    pool.close().await;

    // Only the target has a combined street, kept as the base of the replacement
    assert_eq!(combined.keys().collect::<Vec<_>>(), vec![&target]);
    assert_eq!(combined[&target].id, Some(target_id));
    let keep = &validations[&target];
    assert_eq!(keep.len(), 1);
    assert_eq!(keep[0].action, "keep");
    assert_eq!(
        keep[0].action_details.as_deref(),
        Some("Created as base street for replacement match")
    );
    // The wrong name is replaced by the target, with the similarity of the match
    let replace = &validations[&wrong];
    assert_eq!(replace.len(), 1);
    assert_eq!(replace[0].action, "replace");
    assert_eq!(replace[0].new_normalized.as_deref(), Some(target.as_str()));
    assert_eq!(replace[0].combined_street_id, Some(target_id));
    assert_eq!(replace[0].specific_similarity_percentage, Some(90));
    assert_eq!(replace[0].global_similarity_percentage, Some(85));
    assert_eq!(
        replace[0].action_details.as_deref(),
        Some("User selected replacement: Rue des Pin -> Rue des Pins")
    );
    // The replacement is related to the sources of the wrong name, not of the target
    assert!(replace[0].related_to_osm && !replace[0].related_to_pr);
}

#[tokio::test]
async fn test_add_alternate_to_an_existing_street() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98714;
    reset_municipality(&pool, code).await;

    let alternate = normalized("Chemin du Lac", code);
    let target = normalized("Route 112", code);
    let parsed = parsed_streets(
        code,
        &[
            ("OpenStreetMap", "Chemin du Lac"),
            ("Property Registry", "Route 112"),
        ],
    );
    let streets = AllStreetsByDataSource::default();
    let empty_group = CombinedStreetGroup::new(code);
    let data = ValidationData {
        municipality_code: code,
        existing_data: &empty_group,
        all_streets_by_data_source: &streets,
        all_parsed_streets_by_data_source: &parsed,
    };
    let target_id = data.keep(&target).await.unwrap();

    // The target already has a combined street: no new street, no new keep validation
    let reloaded = group(code).await;
    let data = ValidationData {
        existing_data: &reloaded,
        ..data
    };
    let linked_id = data
        .link(&alternate, &target, LinkKind::AddAlternate, None, true)
        .await
        .unwrap();

    let combined = combined_streets(code).await;
    let validations = validations(code).await;
    delete_municipality(&pool, code).await;
    pool.close().await;

    assert_eq!(linked_id, target_id);
    assert_eq!(combined.len(), 1);
    assert_eq!(validations[&target].len(), 1);
    let add_alternate = &validations[&alternate];
    assert_eq!(add_alternate.len(), 1);
    assert_eq!(add_alternate[0].action, "add_alternate");
    assert_eq!(
        add_alternate[0].new_normalized.as_deref(),
        Some(target.as_str())
    );
    assert_eq!(add_alternate[0].combined_street_id, Some(target_id));
    assert_eq!(add_alternate[0].specific_similarity_percentage, None);
    assert_eq!(
        add_alternate[0].action_details.as_deref(),
        Some("User searched and selected add alternate: Chemin du Lac -> Route 112")
    );
}

#[tokio::test]
async fn test_edit_action() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98715;

    let wrong = normalized("Rue Saint Jean", code);
    let corrected = normalized("Rue Saint-Jean-Baptiste", code);
    let parsed = parsed_streets(code, &[("OpenStreetMap", "Rue Saint Jean")]);
    let streets = AllStreetsByDataSource::default();

    // (whether the wrong name is kept first, so it already has a combined street)
    for kept_first in [false, true] {
        reset_municipality(&pool, code).await;
        let empty_group = CombinedStreetGroup::new(code);
        let data = ValidationData {
            municipality_code: code,
            existing_data: &empty_group,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        let kept_id = if kept_first {
            Some(data.keep(&wrong).await.unwrap())
        } else {
            None
        };
        let reloaded = group(code).await;
        let data = ValidationData {
            existing_data: &reloaded,
            ..data
        };
        let id = data
            .edit(&wrong, "  Rue Saint-Jean-Baptiste ")
            .await
            .unwrap();

        let combined = combined_streets(code).await;
        let validations = validations(code).await;
        delete_municipality(&pool, code).await;

        // The corrected name has its combined street, with the sources of the wrong name
        let corrected_street = &combined[&corrected];
        assert!(corrected_street.is_in_osm, "kept first: {kept_first}");
        // The validation stays on the combined street of the wrong name when there is one
        assert_eq!(
            id,
            kept_id.unwrap_or(corrected_street.id.unwrap()),
            "kept first: {kept_first}"
        );
        let edit = validations[&wrong]
            .iter()
            .find(|validation| validation.action == "edit")
            .expect("edit validation");
        assert_eq!(edit.new_normalized.as_deref(), Some(corrected.as_str()));
        assert_eq!(edit.combined_street_id, Some(id));
        assert_eq!(
            edit.action_details.as_deref(),
            Some("User manually edited: Rue Saint Jean -> Rue Saint-Jean-Baptiste")
        );
    }
    pool.close().await;
}

#[tokio::test]
async fn test_ignore_actions() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98716;
    reset_municipality(&pool, code).await;

    // Ignored in the municipality: the combined street is created with the ignored status
    let local_name = "Rue de la Gare";
    let local = normalized(local_name, code);
    save_ignored_street(
        local_name,
        &local,
        Some(code),
        Some("Not in the municipality"),
    )
    .await
    .unwrap();
    let local_street = combined_streets(code).await.remove(&local).unwrap();
    remove_ignore_status(&local, Some(code)).await.unwrap();
    let local_after_removal = combined_streets(code).await.remove(&local).unwrap();

    // Ignored in all municipalities: a record without municipality code
    let global_name = "Rue Test Ignorée Partout 98716";
    let global = normalized(global_name, code);
    let globals_table = get_full_combined_streets_table();
    let count_global = || {
        let pool = pool.clone();
        let global = global.clone();
        let query = format!(
            "SELECT COUNT(*) FROM {globals_table} WHERE municipality_code IS NULL AND normalized = $1 AND is_ignored"
        );
        async move {
            sqlx::query_scalar::<_, i64>(&query)
                .bind(&global)
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    save_ignored_street(global_name, &global, None, Some("Not a street"))
        .await
        .unwrap();
    let global_count = count_global().await;
    remove_ignore_status(&global, None).await.unwrap();
    let global_count_after_removal = count_global().await;
    sqlx::query(&format!(
        "DELETE FROM {globals_table} WHERE municipality_code IS NULL AND normalized = $1"
    ))
    .bind(&global)
    .execute(&pool)
    .await
    .unwrap();
    delete_municipality(&pool, code).await;
    pool.close().await;

    assert!(local_street.is_ignored);
    assert_eq!(
        local_street.ignored_reason.as_deref(),
        Some("Not in the municipality")
    );
    assert!(!local_after_removal.is_ignored);
    assert_eq!(global_count, 1);
    assert_eq!(global_count_after_removal, 0);
}
