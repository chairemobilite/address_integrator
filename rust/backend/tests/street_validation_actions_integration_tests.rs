mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses its own municipality code, deleted with its combined streets and validations
// before and after the test:
// - test_keep_and_future_actions: 98711 (keep), 98712 (future)
// - test_replace_creates_and_keeps_the_target: 98713
// - test_add_alternate_to_an_existing_street: 98714
// - test_edit_action: 98715
// - test_ignore_actions: 98716
// - test_perfect_match: 98717
// - test_split_in_sections: 98718
// - test_errored_status: 98719
// - test_attach_to_osm_street: 98721
// - test_attach_from_a_section: 98722
// - test_edit_to_the_name_of_a_street: 98728, and 98729 (other municipality)
// - test_delete_error: 98707 to 98709
// - test_unlink: 98736
// The validate_later action saves nothing (the street comes back in the next session).
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test street_validation_actions_integration_tests

use std::collections::HashMap;

use backend::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, save_errored_street, save_ignored_street,
    CombinedStreetGroup,
};
use backend::cli::street_validation::models::{
    AllParsedStreetsByDataSource, AllStreetsByDataSource,
};
use backend::cli::street_validation::service::{LinkKind, ValidationData, PERFECT_MATCH_DETAILS};
use backend::db::combined::connection::{
    get_full_combined_street_validations_table, get_full_combined_streets_table,
};
use backend::db::combined::split_streets::{get_split_section, get_split_streets};
use backend::db::combined::street_status_queries::{
    delete_error, get_errored_streets, remove_ignore_status, ErroredStreet,
};
use backend::db::combined::streets_crud::get_combined_streets_by_municipality;
use backend::db::combined::validations_queries::{
    delete_confirmation, get_validations_by_old_normalized_by_municipality,
};
use backend::db::dgeq::queries::DgeqStreet;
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

/// Sessions of the test of the name of a kept street: the sources of a session are in a map without
/// order, a new one for each session, so a single session could give the expected name by chance
const KEPT_NAME_SESSIONS: usize = 12;

#[tokio::test]
async fn test_keep_names_the_street_after_its_first_source_by_priority() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98779;
    let chalets = normalized("Chemin des Chalets", code);
    let streets = AllStreetsByDataSource::default();

    let mut corrected_names = Vec::new();
    for _ in 0..KEPT_NAME_SESSIONS {
        reset_municipality(&pool, code).await;
        // The property registry writes the specific part in capitals
        let parsed = parsed_streets(
            code,
            &[
                ("Property Registry", "Chemin des CHALETS"),
                ("Quebec Odonyms", "Chemin des Chalets"),
            ],
        );
        let empty_group = CombinedStreetGroup::new(code);
        let data = ValidationData {
            municipality_code: code,
            existing_data: &empty_group,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        data.keep(&chalets).await.unwrap();
        corrected_names.push(combined_streets(code).await[&chalets].corrected.clone());
    }
    delete_municipality(&pool, code).await;
    pool.close().await;

    // Odonymie Québec comes before the property registry (see `find_parsed_street_with_priority`)
    assert_eq!(
        corrected_names,
        vec![Some("Chemin des Chalets".to_string()); KEPT_NAME_SESSIONS]
    );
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
            ("RQRR", "Rue des Pin"),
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
    // The target is in its own source and in the sources of the wrong name
    let target_street = &combined[&target];
    assert!(target_street.is_in_pr && target_street.is_in_osm && target_street.is_in_rqrr);
    assert_eq!(target_street.rqrr_name.as_deref(), Some("Rue des Pin"));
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
async fn test_delete_confirmation() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;

    // (municipality code, whether another street is replaced by the confirmed one)
    let cases = [(98724, false), (98725, true)];
    for (code, is_replacement_target) in cases {
        reset_municipality(&pool, code).await;
        let pins = normalized("Rue des Pins", code);
        let wrong = normalized("Rue des Pin", code);
        let parsed = parsed_streets(
            code,
            &[
                ("Property Registry", "Rue des Pins"),
                ("OpenStreetMap", "Rue des Pin"),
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
        data.keep(&pins).await.unwrap();
        if is_replacement_target {
            let reloaded = group(code).await;
            let data = ValidationData {
                existing_data: &reloaded,
                ..data
            };
            data.link(&wrong, &pins, LinkKind::Replace, None, false)
                .await
                .unwrap();
        }

        let deleted = delete_confirmation(code, &pins).await.unwrap();
        let deleted_again = delete_confirmation(code, &pins).await.unwrap();

        let combined = combined_streets(code).await;
        let validations = validations(code).await;
        delete_municipality(&pool, code).await;

        let description = format!("replacement target: {is_replacement_target}");
        assert_eq!((deleted, deleted_again), (1, 0), "{description}");
        // The street confirmed is deleted, unless another street is replaced by it
        let expected_streets: Vec<&String> = if is_replacement_target {
            vec![&pins]
        } else {
            vec![]
        };
        assert_eq!(
            combined.keys().collect::<Vec<_>>(),
            expected_streets,
            "{description}"
        );
        let expected_validations: Vec<&String> = if is_replacement_target {
            vec![&wrong]
        } else {
            vec![]
        };
        assert_eq!(
            validations.keys().collect::<Vec<_>>(),
            expected_validations,
            "{description}"
        );
    }
    pool.close().await;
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
async fn test_edit_to_the_name_of_a_street() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let (code, other_code) = (98728, 98729);
    let (misspelled_name, moulin_name) = ("Rue des Erables", "Rue du Moulin");
    let misspelled = normalized(misspelled_name, code);
    let moulin = normalized(moulin_name, code);
    let village = normalized("Chemin du Village", code);
    let parsed = parsed_streets(
        code,
        &[
            ("RQRR", misspelled_name),
            ("RQRR", moulin_name),
            ("OpenStreetMap", "Chemin du Village"),
            ("OpenStreetMap", "Rue des Chennes"),
        ],
    );
    let other_parsed = parsed_streets(other_code, &[("RQRR", moulin_name)]);
    let streets = AllStreetsByDataSource::default();

    let already = format!("Already a street of the municipality: {moulin_name}");
    let errored = "Already a street of the municipality: Rue des Chênes";
    // (state of the streets before, corrected name, error)
    let cases = [
        ("no street of this name", "Rue des Chênes", None),
        ("street corrected to this name", "Rue des Chênes", None),
        ("errored street", "Rue des Chênes", Some(errored)),
        ("own street, other accents", "Rue des Érables", None),
        ("replaced street", moulin_name, None),
        ("ignored street", moulin_name, None),
        ("street of another municipality only", moulin_name, None),
        ("combined street", moulin_name, Some(already.as_str())),
        ("empty name", " ", Some("Empty name")),
    ];
    for (state, corrected_name, expected_error) in cases {
        let is_refused = expected_error.is_some();
        reset_municipality(&pool, code).await;
        reset_municipality(&pool, other_code).await;
        let empty_group = CombinedStreetGroup::new(code);
        let data = ValidationData {
            municipality_code: code,
            existing_data: &empty_group,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        // In all the cases, another municipality has a street of the same name
        ValidationData {
            municipality_code: other_code,
            all_parsed_streets_by_data_source: &other_parsed,
            ..data
        }
        .keep(&moulin)
        .await
        .unwrap();
        match state {
            "own street, other accents" => {
                data.keep(&misspelled).await.unwrap();
            }
            "combined street" => {
                data.keep(&moulin).await.unwrap();
            }
            "replaced street" => {
                data.link(&moulin, &village, LinkKind::Replace, None, false)
                    .await
                    .unwrap();
            }
            "ignored street" => save_ignored_street(moulin_name, code, None).await.unwrap(),
            "street corrected to this name" => {
                data.edit(&normalized("Rue des Chennes", code), corrected_name)
                    .await
                    .unwrap();
            }
            "errored street" => {
                let errored = normalized(corrected_name, code);
                save_errored_street(corrected_name, &errored, code, None)
                    .await
                    .unwrap();
            }
            _ => {}
        }
        let reloaded = group(code).await;
        let data = ValidationData {
            existing_data: &reloaded,
            ..data
        };

        let result = data.edit(&misspelled, corrected_name).await;

        let mut combined = combined_streets(code).await;
        let validations = validations(code).await;
        let other_street = combined_streets(other_code).await.remove(&moulin).unwrap();
        delete_municipality(&pool, code).await;
        delete_municipality(&pool, other_code).await;

        assert_eq!(
            result.err().map(|error| error.to_string()).as_deref(),
            expected_error,
            "{state}"
        );
        let is_edited = validations
            .get(&misspelled)
            .is_some_and(|saved| saved.iter().any(|validation| validation.action == "edit"));
        assert_eq!(is_edited, !is_refused, "{state}");
        assert_eq!(
            other_street.rqrr_name.as_deref(),
            Some(moulin_name),
            "{state}"
        );
        if state == "empty name" {
            assert!(combined.is_empty(), "{state}");
            continue;
        }
        // The corrected street has the RQRR name of the misspelled one, a street already combined keeps its own
        let street = combined
            .remove(&normalized(corrected_name, code))
            .unwrap_or_else(|| panic!("no street {corrected_name}: {state}"));
        let expected_rqrr_name = match state {
            "combined street" => Some(moulin_name),
            "errored street" => None,
            _ => Some(misspelled_name),
        };
        assert_eq!(street.rqrr_name.as_deref(), expected_rqrr_name, "{state}");
        // The sources of the first misspelled name are kept
        let expected_osm_name =
            (state == "street corrected to this name").then_some("Rue des Chennes");
        assert_eq!(street.osm_name.as_deref(), expected_osm_name, "{state}");
        assert!(!street.is_ignored, "{state}");
    }
    pool.close().await;
}

/// Undo of a correction, a replacement or an alternate name: the other name stays only for another reason, and
/// without the sources it had from the unlinked name
#[tokio::test]
async fn test_unlink() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98736;
    // In no source: only the correction of the next ones
    const MARCONI: &str = "Rue Marconi";
    let (osm_name, rqrr_name, other_rqrr_name) = ("Rue Marcony", "Rue Marconni", "Rue Marcconi");
    let (moulin_name, osm_moulin_name) = ("Rue du Moulin", "Rue du Moullin");
    let parsed = parsed_streets(
        code,
        &[
            ("OpenStreetMap", osm_name),
            ("RQRR", rqrr_name),
            ("RQRR", other_rqrr_name),
            ("DGEQ", rqrr_name),
            ("RQRR", moulin_name),
            ("OpenStreetMap", osm_moulin_name),
        ],
    );
    let mut streets = AllStreetsByDataSource::default();
    streets.dgeq.insert(
        normalized(rqrr_name, code),
        DgeqStreet {
            municipality_code: code,
            street_name: rqrr_name.to_string(),
            dgeq_odonym_no_sequence: 7,
            address_count: None,
        },
    );

    enum Action {
        Keep,
        Ignore,
        Edit(&'static str),
        Link(&'static str, LinkKind),
    }
    use Action::{Edit, Ignore, Keep, Link};
    struct Case {
        description: &'static str,
        /// Actions before, on each name
        actions: Vec<(&'static str, Action)>,
        unlinked: &'static str,
        target: &'static str,
        /// (OSM name, RQRR name, DGEQ number) of the target, `None` when it is deleted
        expected: Option<(Option<&'static str>, Option<&'static str>, Option<i32>)>,
    }
    let cases = [
        Case {
            description: "only correction to this name",
            actions: vec![(rqrr_name, Edit(MARCONI))],
            unlinked: rqrr_name,
            target: MARCONI,
            expected: None,
        },
        Case {
            description: "correction from other sources",
            actions: vec![(osm_name, Edit(MARCONI)), (rqrr_name, Edit(MARCONI))],
            unlinked: rqrr_name,
            target: MARCONI,
            expected: Some((Some(osm_name), None, None)),
        },
        Case {
            description: "correction from the same source",
            actions: vec![(rqrr_name, Edit(MARCONI)), (other_rqrr_name, Edit(MARCONI))],
            unlinked: rqrr_name,
            target: MARCONI,
            expected: Some((None, Some(other_rqrr_name), None)),
        },
        Case {
            description: "correction of a confirmed street",
            actions: vec![(rqrr_name, Keep), (rqrr_name, Edit(MARCONI))],
            unlinked: rqrr_name,
            target: MARCONI,
            expected: None,
        },
        Case {
            description: "correction beside the one of a confirmed street",
            actions: vec![
                (osm_name, Edit(MARCONI)),
                (rqrr_name, Keep),
                (rqrr_name, Edit(MARCONI)),
            ],
            unlinked: osm_name,
            target: MARCONI,
            expected: Some((None, Some(rqrr_name), Some(7))),
        },
        Case {
            description: "correction to a name ignored since",
            actions: vec![(rqrr_name, Edit(MARCONI)), (MARCONI, Ignore)],
            unlinked: rqrr_name,
            target: MARCONI,
            expected: Some((None, None, None)),
        },
        Case {
            description: "replacement by a confirmed street",
            actions: vec![
                (moulin_name, Keep),
                (osm_moulin_name, Link(moulin_name, LinkKind::Replace)),
            ],
            unlinked: osm_moulin_name,
            target: moulin_name,
            expected: Some((None, Some(moulin_name), None)),
        },
        Case {
            description: "alternate name of a confirmed street",
            actions: vec![
                (moulin_name, Keep),
                (osm_moulin_name, Link(moulin_name, LinkKind::Replace)),
                (osm_name, Link(moulin_name, LinkKind::AddAlternate)),
            ],
            unlinked: osm_name,
            target: moulin_name,
            expected: Some((Some(osm_moulin_name), Some(moulin_name), None)),
        },
    ];
    for case in cases {
        reset_municipality(&pool, code).await;
        for (original, action) in &case.actions {
            let existing = group(code).await;
            let data = ValidationData {
                municipality_code: code,
                existing_data: &existing,
                all_streets_by_data_source: &streets,
                all_parsed_streets_by_data_source: &parsed,
            };
            let name = normalized(original, code);
            match action {
                Keep => data.keep(&name).await.map(|_| ()),
                Ignore => save_ignored_street(original, code, None).await,
                Edit(corrected) => data.edit(&name, corrected).await.map(|_| ()),
                Link(target, kind) => data
                    .link(&name, &normalized(target, code), *kind, None, false)
                    .await
                    .map(|_| ()),
            }
            .unwrap();
        }
        let existing = group(code).await;
        let data = ValidationData {
            municipality_code: code,
            existing_data: &existing,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        let unlinked = normalized(case.unlinked, code);

        let undone = data.unlink(&unlinked).await.unwrap();

        let combined = combined_streets(code).await;
        let validations = validations(code).await;
        delete_municipality(&pool, code).await;

        let description = case.description;
        assert_eq!(undone, 1, "{description}");
        let is_linked = validations
            .get(&unlinked)
            .is_some_and(|saved| saved.iter().any(|validation| validation.action != "keep"));
        assert!(!is_linked, "{description}");
        let target = combined.get(&normalized(case.target, code));
        assert_eq!(
            target.map(|street| (
                street.osm_name.as_deref(),
                street.rqrr_name.as_deref(),
                street.dgeq_odonym_no_sequence
            )),
            case.expected,
            "{description}"
        );
        if let Some(street) = target {
            assert_eq!(
                (street.is_in_osm, street.is_in_rqrr, street.is_in_dgeq),
                (
                    street.osm_name.is_some(),
                    street.rqrr_name.is_some(),
                    street.dgeq_odonym_no_sequence.is_some()
                ),
                "{description}"
            );
        }
    }
    pool.close().await;
}

#[tokio::test]
async fn test_ignore_actions() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98716;
    reset_municipality(&pool, code).await;

    // The combined street is created with the ignored status
    let local_name = "Rue de la Gare";
    let local = normalized(local_name, code);
    save_ignored_street(local_name, code, Some("Not in the municipality"))
        .await
        .unwrap();
    let local_street = combined_streets(code).await.remove(&local).unwrap();
    remove_ignore_status(&local, code).await.unwrap();
    let local_after_removal = combined_streets(code).await.remove(&local).unwrap();

    delete_municipality(&pool, code).await;
    pool.close().await;

    assert!(local_street.is_ignored);
    assert_eq!(
        local_street.ignored_reason.as_deref(),
        Some("Not in the municipality")
    );
    assert!(!local_after_removal.is_ignored);
}

#[tokio::test]
async fn test_perfect_match() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98717;
    reset_municipality(&pool, code).await;

    let erables = normalized("Rue des Érables", code);
    let parsed = parsed_streets(
        code,
        &[
            ("RQRR", "Rue des Érables"),
            ("Property Registry", "RUE DES ERABLES"),
            ("OpenStreetMap", "Rue des Érables"),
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
    let id = data
        .perfect_match(&erables, "Rue des Érables")
        .await
        .unwrap();

    let combined = combined_streets(code).await;
    let validations = validations(code).await;
    delete_municipality(&pool, code).await;
    pool.close().await;

    // Named after the chosen street name, with the sources and RQRR name of the normalized name
    let street = &combined[&erables];
    assert_eq!(street.id, Some(id));
    assert_eq!(street.corrected.as_deref(), Some("Rue des Érables"));
    assert!(street.is_in_pr && street.is_in_osm);
    assert_eq!(street.rqrr_name.as_deref(), Some("Rue des Érables"));
    let keep = &validations[&erables];
    assert_eq!(keep.len(), 1);
    assert_eq!(keep[0].action, "keep");
    assert_eq!(
        keep[0].action_details.as_deref(),
        Some(PERFECT_MATCH_DETAILS)
    );
    assert!(keep[0].related_to_rqrr && keep[0].related_to_pr && keep[0].related_to_osm);
}

#[tokio::test]
async fn test_add_new_sources() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98726;
    reset_municipality(&pool, code).await;

    let pins = normalized("Rue des Pins", code);
    let erables = normalized("Rue des Érables", code);
    // Rue des Pins is confirmed before OpenStreetMap has it, Rue des Érables with all its sources
    let parsed_before = parsed_streets(
        code,
        &[
            ("RQRR", "Rue des Pins"),
            ("Property Registry", "RUE DES PINS"),
            ("RQRR", "Rue des Érables"),
            ("OpenStreetMap", "Rue des Érables"),
        ],
    );
    let streets = AllStreetsByDataSource::default();
    let empty_group = CombinedStreetGroup::new(code);
    let data = ValidationData {
        municipality_code: code,
        existing_data: &empty_group,
        all_streets_by_data_source: &streets,
        all_parsed_streets_by_data_source: &parsed_before,
    };
    data.keep(&pins).await.unwrap();
    data.keep(&erables).await.unwrap();

    // Rue des Pins is then added in OpenStreetMap, and Rue des Érables is no longer in it
    let parsed_after = parsed_streets(
        code,
        &[
            ("RQRR", "Rue des Pins"),
            ("Property Registry", "RUE DES PINS"),
            ("OpenStreetMap", "Rue des Pins"),
            ("RQRR", "Rue des Érables"),
        ],
    );
    let reloaded = group(code).await;
    let data = ValidationData {
        existing_data: &reloaded,
        all_parsed_streets_by_data_source: &parsed_after,
        ..data
    };
    let updated = data.add_new_sources().await.unwrap();

    let combined = combined_streets(code).await;
    delete_municipality(&pool, code).await;
    pool.close().await;

    assert_eq!(updated, 1);
    let pins_street = &combined[&pins];
    assert!(pins_street.is_in_rqrr && pins_street.is_in_pr && pins_street.is_in_osm);
    assert_eq!(pins_street.osm_name.as_deref(), Some("Rue des Pins"));
    assert_eq!(pins_street.pr_name.as_deref(), Some("RUE DES PINS"));
    // A source is never removed
    assert!(combined[&erables].is_in_osm);
}

#[tokio::test]
async fn test_split_in_sections() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98718;
    reset_municipality(&pool, code).await;

    let principale = normalized("Rue Principale", code);
    let north = normalized("Rue Principale (Nord)", code);
    let south = normalized("Rue Principale (Sud)", code);
    // Odonymie Québec spells the north section differently: its discriminator is to propose too
    let qo_north = normalized("Rue Principale (Secteur Nord)", code);
    let parsed = parsed_streets(
        code,
        &[
            ("RQRR", "Rue Principale"),
            ("Quebec Odonyms", "Rue Principale (Secteur Nord)"),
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
    let sections = [
        (
            " Nord ".to_string(),
            vec!["101".to_string(), "102".to_string()],
            Some(qo_north.clone()),
        ),
        ("Sud".to_string(), vec!["103".to_string()], None),
    ];
    let ids = data.split(&principale, &sections).await.unwrap();

    let combined = combined_streets(code).await;
    let validations = validations(code).await;
    let split_streets = get_split_streets(code).await.unwrap();
    // (id, RQRR segment ids, discriminator to propose to Odonymie Québec) of each section
    let proposed: HashMap<i32, (Vec<String>, bool)> =
        sqlx::query_as::<_, (i32, Vec<String>, bool)>(&format!(
            "SELECT id, rqrr_segment_ids, proposed_qo_discriminator FROM {} \
             WHERE municipality_code = $1 AND proposed_rqrr_discriminator",
            get_full_combined_streets_table()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|(id, segments, proposed_qo)| (id, (segments, proposed_qo)))
        .collect();
    delete_municipality(&pool, code).await;
    pool.close().await;

    // One combined street per section, none for the split street
    assert_eq!(ids.len(), 2);
    assert!(!combined.contains_key(&principale));
    let (north_street, south_street) = (&combined[&north], &combined[&south]);
    assert_eq!(
        (north_street.id, south_street.id),
        (Some(ids[0]), Some(ids[1]))
    );
    assert_eq!(
        north_street.qo_name.as_deref(),
        Some("Rue Principale (Secteur Nord)")
    );
    assert!(north_street.is_in_qo && !south_street.is_in_qo);
    assert_eq!(
        proposed[&ids[0]],
        (vec!["101".to_string(), "102".to_string()], true)
    );
    assert_eq!(proposed[&ids[1]], (vec!["103".to_string()], false));
    // The split street keeps one validation per section, and the sections point back to it
    let keeps = &validations[&principale];
    let mut new_names: Vec<_> = keeps
        .iter()
        .map(|validation| {
            (
                validation.action.as_str(),
                validation.new_normalized.clone(),
            )
        })
        .collect();
    new_names.sort();
    assert_eq!(
        new_names,
        vec![("keep", Some(north.clone())), ("keep", Some(south.clone()))]
    );
    assert_eq!(split_streets.get(&ids[0]), Some(&principale));
    assert_eq!(split_streets.get(&ids[1]), Some(&principale));
}

#[tokio::test]
async fn test_split_a_street_with_a_discriminator() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98723;
    reset_municipality(&pool, code).await;

    // The RQRR writes its discriminator before the orientation
    let rqrr_name = "Boulevard des Essais (Nord) Ouest";
    let parsed = parsed_streets(code, &[("RQRR", rqrr_name)]);
    let streets = AllStreetsByDataSource::default();
    let empty_group = CombinedStreetGroup::new(code);
    let data = ValidationData {
        municipality_code: code,
        existing_data: &empty_group,
        all_streets_by_data_source: &streets,
        all_parsed_streets_by_data_source: &parsed,
    };
    // The road segments of the second section have a wrong discriminator in the RQRR
    let sections = [
        ("Nord".to_string(), vec!["101".to_string()], None),
        ("Sud".to_string(), vec!["102".to_string()], None),
    ];
    let ids = data
        .split(&normalized(rqrr_name, code), &sections)
        .await
        .unwrap();

    // A discriminator with another one in parentheses is refused: nothing is saved
    let doubled = [("Sud (Est)".to_string(), vec!["103".to_string()], None)];
    let refused = data.split(&normalized(rqrr_name, code), &doubled).await;

    let combined = combined_streets(code).await;
    let split_streets = get_split_streets(code).await.unwrap();
    delete_municipality(&pool, code).await;
    pool.close().await;

    assert!(refused.is_err());
    // Each section has its discriminator instead of the RQRR one
    let mut names: Vec<_> = combined
        .values()
        .map(|street| {
            (
                street.id,
                street.corrected.as_deref(),
                street.discriminator.as_deref(),
            )
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            (
                Some(ids[0]),
                Some("Boulevard des Essais Ouest (Nord)"),
                Some("Nord")
            ),
            (
                Some(ids[1]),
                Some("Boulevard des Essais Ouest (Sud)"),
                Some("Sud")
            ),
        ]
    );
    assert_eq!(split_streets.len(), 2);
}

#[tokio::test]
async fn test_attach_to_osm_street() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98721;
    reset_municipality(&pool, code).await;

    // The RQRR has the discriminator before the orientation, OSM (`official_name`) after it
    let west = normalized("Boulevard Dagenais (Ouest-Ville) Ouest", code);
    let east = normalized("Boulevard Dagenais Ouest (Est-Ville)", code);
    let combined_name = normalized("Rue Déjà Combinée (Est-Ville)", code);
    let parsed = parsed_streets(
        code,
        &[
            ("RQRR", "Boulevard Dagenais (Ouest-Ville) Ouest"),
            ("RQRR", "Rue Déjà Combinée (Ouest-Ville)"),
            ("RQA", "Boulevard Dagenais (Ouest-Ville) Ouest"),
            ("OpenStreetMap", "Boulevard Dagenais Ouest (Est-Ville)"),
            ("OpenStreetMap", "Boulevard Dagenais Ouest"),
            ("OpenStreetMap", "Rue Principale (Est-Ville)"),
            ("OpenStreetMap", "Rue Déjà Combinée (Est-Ville)"),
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
    data.keep(&combined_name).await.unwrap();
    let group = group(code).await;
    let data = ValidationData {
        existing_data: &group,
        ..data
    };
    let segments = vec!["201".to_string(), "202".to_string()];
    let refused = [
        ("no road segment", west.clone(), east.clone(), vec![]),
        (
            "target not in OSM",
            west.clone(),
            normalized("Boulevard Dagenais Ouest (Nord-Ville)", code),
            segments.clone(),
        ),
        (
            "target without discriminator",
            west.clone(),
            normalized("Boulevard Dagenais Ouest", code),
            segments.clone(),
        ),
        (
            "target of another street name",
            west.clone(),
            normalized("Rue Principale (Est-Ville)", code),
            segments.clone(),
        ),
        (
            "target already a street of the municipality",
            normalized("Rue Déjà Combinée (Ouest-Ville)", code),
            combined_name.clone(),
            segments.clone(),
        ),
    ];
    let mut refusals = Vec::new();
    for (description, street, target, segment_ids) in &refused {
        refusals.push((
            *description,
            data.attach(street, target, segment_ids, None)
                .await
                .is_err(),
        ));
    }
    let id = data.attach(&west, &east, &segments, None).await.unwrap();

    let combined = combined_streets(code).await;
    let validations = validations(code).await;
    let proposed: Vec<(i32, Vec<String>)> = sqlx::query_as(&format!(
        "SELECT id, rqrr_segment_ids FROM {} WHERE municipality_code = $1 AND proposed_rqrr_discriminator",
        get_full_combined_streets_table()
    ))
    .bind(code)
    .fetch_all(&pool)
    .await
    .unwrap();
    delete_municipality(&pool, code).await;
    pool.close().await;

    for (description, is_refused) in refusals {
        assert!(is_refused, "{description}");
    }
    // The section is the street of the OSM name, with the RQRR and RQA names of the road segments; the street
    // they come from is not combined by the action
    assert!(!combined.contains_key(&west));
    let section = &combined[&east];
    assert_eq!(section.id, Some(id));
    assert_eq!(
        section.corrected.as_deref(),
        Some("Boulevard Dagenais Ouest (Est-Ville)")
    );
    assert_eq!(section.discriminator.as_deref(), Some("Est-Ville"));
    assert_eq!(
        section.rqrr_name.as_deref(),
        Some("Boulevard Dagenais (Ouest-Ville) Ouest")
    );
    assert_eq!(
        section.rqa_name.as_deref(),
        Some("Boulevard Dagenais (Ouest-Ville) Ouest")
    );
    assert!(section.is_in_rqrr && !section.is_in_osm && !section.is_in_pr);
    assert_eq!(proposed, vec![(id, segments)]);
    // Validated on its own name: the street of the road segments keeps no trace, and is still to validate
    assert!(!validations.contains_key(&west));
    let keeps: Vec<_> = validations[&east]
        .iter()
        .map(|validation| {
            (
                validation.action.as_str(),
                validation.new_normalized.clone(),
            )
        })
        .collect();
    assert_eq!(keeps, vec![("keep", None)]);
}

#[tokio::test]
async fn test_attach_from_a_section() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98722;
    reset_municipality(&pool, code).await;

    let principale = normalized("Rue Principale", code);
    let north = normalized("Rue Principale (Nord)", code);
    let south = normalized("Rue Principale (Sud)", code);
    let west = normalized("Rue Principale (Ouest-Ville)", code);
    let east = normalized("Rue Principale (Est-Ville)", code);
    let parsed = parsed_streets(
        code,
        &[
            ("RQRR", "Rue Principale"),
            ("OpenStreetMap", "Rue Principale (Ouest-Ville)"),
            ("OpenStreetMap", "Rue Principale (Est-Ville)"),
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
    let sections = [
        (
            "Nord".to_string(),
            vec!["101".to_string(), "102".to_string()],
            None,
        ),
        ("Sud".to_string(), vec!["103".to_string()], None),
    ];
    let split_ids = data.split(&principale, &sections).await.unwrap();
    let north_section = get_split_section(code, &north).await.unwrap().unwrap();
    let is_split_street_a_section = get_split_section(code, &principale)
        .await
        .unwrap()
        .is_some();
    // A part of the north section, then the whole south section
    let west_id = data
        .attach(&principale, &west, &["101".to_string()], Some(split_ids[0]))
        .await
        .unwrap();
    let east_id = data
        .attach(&principale, &east, &["103".to_string()], Some(split_ids[1]))
        .await
        .unwrap();
    let is_attached_a_split_section = get_split_section(code, &west).await.unwrap().is_some();

    let combined = combined_streets(code).await;
    let split_streets = get_split_streets(code).await.unwrap();
    let mut proposed: Vec<(i32, Vec<String>)> = sqlx::query_as(&format!(
        "SELECT id, rqrr_segment_ids FROM {} WHERE municipality_code = $1 AND proposed_rqrr_discriminator",
        get_full_combined_streets_table()
    ))
    .bind(code)
    .fetch_all(&pool)
    .await
    .unwrap();
    proposed.sort();
    delete_municipality(&pool, code).await;
    pool.close().await;

    assert_eq!(
        (
            north_section.id,
            north_section.split_normalized,
            north_section.segment_ids
        ),
        (
            split_ids[0],
            principale.clone(),
            vec!["101".to_string(), "102".to_string()]
        )
    );
    assert!(!is_split_street_a_section);
    assert!(is_attached_a_split_section);
    // The north section keeps its other road segment, the south section left without one is deleted
    assert!(combined.contains_key(&north) && !combined.contains_key(&south));
    assert_eq!(
        proposed,
        vec![
            (split_ids[0], vec!["102".to_string()]),
            (west_id, vec!["101".to_string()]),
            (east_id, vec!["103".to_string()]),
        ]
    );
    // The sections named as in OSM are sections of the split street, deleted with it when the split is undone
    let mut section_ids: Vec<i32> = split_streets
        .iter()
        .filter(|(_, split_street)| **split_street == principale)
        .map(|(id, _)| *id)
        .collect();
    section_ids.sort();
    assert_eq!(section_ids, vec![split_ids[0], west_id, east_id]);
}

#[tokio::test]
async fn test_errored_status() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;
    let code = 98719;
    reset_municipality(&pool, code).await;
    let name = "Rue du Moulin";
    let moulin = normalized(name, code);

    save_errored_street(name, &moulin, code, Some("Wrong name in the RQA"))
        .await
        .unwrap();

    let street = combined_streets(code).await.remove(&moulin).unwrap();
    delete_municipality(&pool, code).await;
    assert!(street.is_errored);
    assert_eq!(
        street.error_reason.as_deref(),
        Some("Wrong name in the RQA")
    );
    assert!(!street.is_ignored);
    pool.close().await;
}

#[tokio::test]
async fn test_delete_error() {
    skip_if_no_integration_tests!();
    let pool = common::create_test_pool().await;

    struct Case {
        description: &'static str,
        code: i32,
        name: &'static str,
        reason: Option<&'static str>,
        /// Confirmed before the error: its combined street and its validation stay
        is_confirmed: bool,
    }
    let cases = [
        Case {
            description: "only errored",
            code: 98707,
            name: "Rue du Moulin",
            reason: Some("Wrong name in the RQA"),
            is_confirmed: false,
        },
        Case {
            // A combined street which is not errored cannot have this name
            description: "unknown parentheses, without reason",
            code: 98708,
            name: "Rue du Moulin (Non-divisée)",
            reason: None,
            is_confirmed: false,
        },
        Case {
            description: "confirmed before",
            code: 98709,
            name: "Rue du Moulin",
            reason: Some("Wrong name in the RQA"),
            is_confirmed: true,
        },
    ];
    for case in cases {
        let (code, description) = (case.code, case.description);
        reset_municipality(&pool, code).await;
        let moulin = normalized(case.name, code);
        let pins = normalized("Rue des Pins", code);
        if case.is_confirmed {
            let parsed = parsed_streets(code, &[("OpenStreetMap", case.name)]);
            let data = ValidationData {
                municipality_code: code,
                existing_data: &CombinedStreetGroup::new(code),
                all_streets_by_data_source: &AllStreetsByDataSource::default(),
                all_parsed_streets_by_data_source: &parsed,
            };
            data.keep(&moulin).await.unwrap();
        }
        save_errored_street(case.name, &moulin, code, case.reason)
            .await
            .unwrap();
        // Another errored street, whose error is not undone
        save_errored_street("Rue des Pins", &pins, code, None)
            .await
            .unwrap();

        let errored_before = get_errored_streets(code).await.unwrap();
        let undone = delete_error(code, &moulin).await.unwrap();
        let undone_again = delete_error(code, &moulin).await.unwrap();

        let errored_after = get_errored_streets(code).await.unwrap();
        let street = combined_streets(code).await.remove(&moulin);
        let validations = validations(code).await;
        delete_municipality(&pool, code).await;

        let other = ErroredStreet {
            normalized: pins,
            name: "Rue des Pins".to_string(),
            reason: None,
        };
        let errored = ErroredStreet {
            normalized: moulin.clone(),
            name: case.name.to_string(),
            reason: case.reason.map(str::to_string),
        };
        assert_eq!(
            errored_before,
            vec![other.clone(), errored],
            "{description}"
        );
        assert_eq!((undone, undone_again), (true, false), "{description}");
        assert_eq!(errored_after, vec![other], "{description}");
        // Without its combined street, the street is to validate again
        assert_eq!(
            street.map(|street| (street.is_errored, street.error_reason)),
            case.is_confirmed.then_some((false, None)),
            "{description}"
        );
        assert_eq!(
            validations.contains_key(&moulin),
            case.is_confirmed,
            "{description}"
        );
    }
    pool.close().await;
}
