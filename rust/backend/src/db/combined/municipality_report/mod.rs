//! Report of the validation of the streets and addresses of a municipality: counts and lists of what was combined,
//! corrected, ignored and reported, as titled tables which the UI shows and exports. In French, as the UI.

use anyhow::Result;
use serde::Serialize;

use super::combination_errors::get_street_combinations;
use super::completeness::get_complete_ids;
use super::interpolation_lines::{get_interpolation_lines, line_states};
use super::linked_streets::get_linked_streets;
use super::manual_actions::get_manual_actions;
use super::matched_addresses::get_municipality_addresses_geojson;
use super::split_streets::get_split_streets;
use super::streets_crud::get_combined_streets_by_municipality;
use super::validation_summaries::get_validation_summary;
use crate::db::get_shared_pool;
use crate::db::quebec_municipalities::queries::get_municipality_by_code;
use crate::db::quebec_odonyms::reported_differences::get_reports as get_qo_reports;
use crate::db::rqa::address_history::{get_address_changes, get_version_change_counts};
use crate::db::rqa::unit_counts::get_unit_counts;
use crate::db::rqrr::ignored_differences::get_lapsed_ignored_differences;
use crate::db::rqrr::reported_differences::{get_intervention_counts, get_reported_rqrr_names};

mod addresses;
mod coverage;
mod interpolations;
mod rqa_changes;
mod streets;

/// Table of a report: counts (a label and its number) or a list (e.g. the ignored addresses with their reason)
#[derive(Debug, PartialEq, Serialize)]
pub struct ReportTable {
    pub title: String,
    pub columns: Vec<String>,
    /// One cell per column
    pub rows: Vec<Vec<String>>,
}

impl ReportTable {
    /// * `title` - Title of the table
    /// * `columns` - Titles of its columns
    /// * `rows` - Its rows, one cell per column
    fn new(title: &str, columns: &[&str], rows: Vec<Vec<String>>) -> Self {
        Self {
            title: title.to_string(),
            columns: columns.iter().map(|column| column.to_string()).collect(),
            rows,
        }
    }

    /// Table of counts, each with its label
    ///
    /// * `title` - Title of the table
    /// * `label` - Title of the column of the labels
    /// * `counts` - Labels and their count
    fn counts(title: &str, label: &str, counts: Vec<(String, usize)>) -> Self {
        Self::new(
            title,
            &[label, "Nombre"],
            counts
                .into_iter()
                .map(|(label, count)| vec![label, count.to_string()])
                .collect(),
        )
    }
}

/// Part of a report, e.g. the streets
#[derive(Debug, PartialEq, Serialize)]
pub struct ReportSection {
    pub title: String,
    pub tables: Vec<ReportTable>,
}

/// Report of the validation of a municipality, see `get_municipality_report`
#[derive(Debug, Serialize)]
pub struct MunicipalityReport {
    pub municipality_code: i32,
    pub municipality_name: String,
    /// Local date of the report, `YYYY-MM-DD`
    pub date: String,
    pub sections: Vec<ReportSection>,
}

/// Report of the validation of the streets and addresses of a municipality, from its combined streets with the
/// actions of the user on them and the addresses of its address validation (see
/// `get_municipality_addresses_geojson`). All the addresses of the municipality are matched: long in a large one.
/// A municipality with OSM address interpolation lines has their state, with those to delete from OSM (see
/// `interpolations::interpolations_section`). Once its street names are validated, the report also has the
/// coverage of its RQRR road segments and OSM streets (see `coverage::coverage_section`). With several versions of the
/// RQA in its history, the report ends with what changed in the addresses of the municipality in each one (see
/// `rqa_changes::rqa_changes_section`).
///
/// * `municipality_code` - Municipality of the report
pub async fn get_municipality_report(municipality_code: i32) -> Result<MunicipalityReport> {
    let municipality_name = get_municipality_by_code(municipality_code)
        .await?
        .map(|municipality| municipality.name)
        .unwrap_or_default();
    let complete_ids = get_complete_ids(municipality_code).await?;
    let split_streets = get_split_streets(municipality_code).await?;
    let mut manual_actions = get_manual_actions(municipality_code).await?;
    let combined_streets = get_combined_streets_by_municipality(municipality_code)
        .await?
        .into_iter()
        .filter(|street| !street.is_errored)
        .map(|street| streets::ReportedStreet {
            complete: street.id.is_some_and(|id| complete_ids.contains(&id)),
            split_from: street.id.and_then(|id| split_streets.get(&id).cloned()),
            manual_actions: street
                .id
                .and_then(|id| manual_actions.remove(&id))
                .unwrap_or_default(),
            street,
        })
        .collect::<Vec<_>>();
    let addresses = get_municipality_addresses_geojson(municipality_code).await?;
    let features = addresses["features"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let lines = get_interpolation_lines(municipality_code).await?;
    // The road segments and streets are combined only once the street names are validated
    let coverage = match get_validation_summary(municipality_code).await? {
        Some(_) => Some(coverage::coverage_section(
            &coverage::get_source_scopes(municipality_code).await?,
            &get_street_combinations(municipality_code, None).await?,
        )),
        None => None,
    };
    let pool = get_shared_pool().await;
    let mut sections = vec![
        streets::streets_section(
            &combined_streets,
            &get_linked_streets(municipality_code).await?,
            &get_reported_rqrr_names(municipality_code).await?,
            &get_intervention_counts(municipality_code).await?,
            &get_qo_reports(municipality_code).await?,
            &get_lapsed_ignored_differences(municipality_code).await?,
        ),
        addresses::addresses_section(features, &get_unit_counts(municipality_code, &pool).await?),
    ];
    sections.extend(interpolations::interpolations_section(
        &lines,
        &line_states(&lines, features, municipality_code),
    ));
    sections.extend(coverage);
    sections.extend(rqa_changes::rqa_changes_section(
        &get_version_change_counts(municipality_code, &pool).await?,
        &get_address_changes(municipality_code, &pool).await?,
    ));
    Ok(MunicipalityReport {
        municipality_code,
        municipality_name,
        date: chrono::Local::now().format("%Y-%m-%d").to_string(),
        sections,
    })
}
