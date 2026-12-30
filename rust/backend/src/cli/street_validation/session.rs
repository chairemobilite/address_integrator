//! Street validation session of one municipality, without terminal I/O (used by the web interface).
//! Applies the same selection, ordering and similarity rules as the CLI.

use anyhow::{anyhow, Result};
use serde::Serialize;
use shared::types::parsed_street::ParsedStreet;
use shared::types::{CombinedStreet, CombinedStreetValidationSimplified};
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::{
    get_combined_group_for_municipality, CombinedStreetGroup,
};
use crate::cli::street_validation::data_fetcher::fetch_all_streets_from_sources;
use crate::cli::street_validation::helpers::{
    calculate_potential_matches, categorize_normalizeds, find_original_name_with_priority,
    find_parsed_street, get_osm_alt_names, get_sources_for_normalized, NormalizedCategories,
};
use crate::cli::street_validation::input::street_search::search_streets_by_name;
use crate::cli::street_validation::models::{
    sort_by_specific, AllParsedStreetsByDataSource, AllStreetsByDataSource, DATA_SOURCES,
};
use crate::cli::street_validation::service::ValidationData;
use crate::cli::street_validation::service::PERFECT_MATCH_DETAILS;
use crate::cli::street_validation::street_processing::{
    get_invalid_parentheses_keys, get_keys_to_check, process_perfect_matches,
};
use crate::db::combined::discriminated_names::get_discriminated_names;
use crate::db::combined::streets_crud::delete_automatic_combined;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatches::{get_keys_with_near_osm_base, get_osm_mismatched_keys};

/// Maximum number of potential matches sent for a street
const MAX_CANDIDATES: usize = 25;

/// Maximum number of streets found by a search. Chosen by us: a longer search term finds the others.
const MAX_SEARCH_RESULTS: usize = 25;

/// Street of the validation queue or of a search result
#[derive(Debug, Serialize)]
pub struct StreetSummary {
    pub normalized: String,
    pub name: String,
    /// RQRR odonym, to show the street on the map, `None` when not in RQRR
    pub rqrr_name: Option<String>,
    /// Source abbreviations (RQRR, PR, QO, OSM, ODA, DGEQ, RQA)
    pub sources: Vec<&'static str>,
    /// Whether the name has parentheses that are not a known discriminator (see
    /// `get_invalid_parentheses_keys`): it is to correct, ignore or postpone, not to keep as it is
    pub has_invalid_parentheses: bool,
}

/// Name of the street in one source
#[derive(Debug, Serialize)]
pub struct SourceName {
    pub source: &'static str,
    pub name: String,
}

/// Potential match of a street, by decreasing core similarity
#[derive(Debug, Serialize)]
pub struct Candidate {
    #[serde(flatten)]
    pub street: StreetSummary,
    pub core_similarity: i16,
    pub global_similarity: i16,
}

/// Everything shown to validate one street
#[derive(Debug, Serialize)]
pub struct StreetDetail {
    #[serde(flatten)]
    pub street: StreetSummary,
    pub parsed: ParsedStreet,
    pub names_by_source: Vec<SourceName>,
    pub rqa_address_count: Option<i32>,
    pub dgeq_address_count: Option<i32>,
    /// [longitude, latitude] of a RQA address of the street
    pub position: Option<[f64; 2]>,
    pub osm_alt_names: Vec<String>,
    pub combined: Option<CombinedStreet>,
    pub validations: Vec<CombinedStreetValidationSimplified>,
    pub candidates: Vec<Candidate>,
}

/// Validation progress of the municipality
#[derive(Debug, Serialize)]
pub struct SessionSummary {
    pub municipality_code: i32,
    /// Streets in all the required sources and not saved yet (saved with `save_perfect_matches`, except
    /// those differing between RQRR and OSM)
    pub perfect_matches_to_save: usize,
    /// Streets in all the required sources, but with a RQRR road segment or an OSM street differing
    /// from the other source, sorted by specific
    pub osm_mismatched: Vec<StreetSummary>,
    /// Streets in all the required sources, but to check by the user before being combined (RQRR street
    /// in several parts or with an ambiguous discriminator, see `get_keys_to_check`), sorted by specific
    pub to_check: Vec<StreetSummary>,
    /// Normalized names of the `to_check` streets with an OSM street named without their discriminator near
    /// them (see `get_keys_with_near_osm_base`), sorted: the others have none to correct in OSM
    pub osm_without_discriminator: Vec<String>,
    /// Streets left to validate (not in all the required sources), in validation order
    pub queue: Vec<StreetSummary>,
    /// Whether the whole validation ran, all its steps included, and nothing changed the streets since: set
    /// by the validation started by the user only, not by the one following an OSM download or a decision,
    /// which skips steps and only keeps it when it changes nothing, nor by an action. The municipality is
    /// shown as complete only with it.
    pub fully_validated: bool,
}

/// Numbers of combined streets written by `ValidationSession::save_perfect_matches`
pub struct SavedStreets {
    pub perfect_matches: usize,
    /// Streets already combined which are in more sources
    pub with_new_sources: usize,
}

/// Source data and saved decisions of one municipality, kept while it is validated
pub struct ValidationSession {
    pub municipality_code: i32,
    existing_data: CombinedStreetGroup,
    all_streets_by_data_source: AllStreetsByDataSource,
    all_parsed_streets_by_data_source: AllParsedStreetsByDataSource,
    /// Normalized names differing between RQRR and OSM, see `get_osm_mismatched_keys`
    osm_mismatched_keys: HashSet<String>,
    /// Normalized names to check by the user before being combined, see `get_keys_to_check`, and those with
    /// invalid parentheses
    keys_to_check: HashSet<String>,
    /// Normalized names with parentheses that are not a known discriminator, see
    /// `get_invalid_parentheses_keys`
    invalid_parentheses_keys: HashSet<String>,
    /// Normalized names of the RQRR streets with a discriminator having an OSM street named without it near
    /// them, see `get_keys_with_near_osm_base`
    near_osm_base_keys: HashSet<String>,
    /// Streets postponed in this session (validate later, keep current status)
    postponed: HashSet<String>,
}

impl ValidationSession {
    /// Load the streets of all sources and the saved decisions of a municipality
    pub async fn load(municipality_code: i32) -> Result<Self> {
        let (all_streets_by_data_source, all_parsed_streets_by_data_source) =
            fetch_all_streets_from_sources(municipality_code).await?;
        let near_osm_base_keys = get_keys_with_near_osm_base(municipality_code).await?;
        let invalid_parentheses_keys = get_invalid_parentheses_keys(
            municipality_code,
            &all_parsed_streets_by_data_source,
            &get_discriminated_names(municipality_code).await?,
        );
        let mut keys_to_check = get_keys_to_check(
            municipality_code,
            &all_parsed_streets_by_data_source,
            &near_osm_base_keys,
        )
        .await?;
        keys_to_check.extend(invalid_parentheses_keys.iter().cloned());
        Ok(Self {
            municipality_code,
            existing_data: get_combined_group_for_municipality(municipality_code).await?,
            osm_mismatched_keys: get_osm_mismatched_keys(municipality_code).await?,
            keys_to_check,
            invalid_parentheses_keys,
            near_osm_base_keys,
            all_streets_by_data_source,
            all_parsed_streets_by_data_source,
            postponed: HashSet::new(),
        })
    }

    /// Reload the saved decisions, after an action
    pub async fn reload(&mut self) -> Result<()> {
        self.existing_data = get_combined_group_for_municipality(self.municipality_code).await?;
        Ok(())
    }

    /// Data needed by the validation actions
    pub fn data(&self) -> ValidationData<'_> {
        ValidationData {
            municipality_code: self.municipality_code,
            existing_data: &self.existing_data,
            all_streets_by_data_source: &self.all_streets_by_data_source,
            all_parsed_streets_by_data_source: &self.all_parsed_streets_by_data_source,
        }
    }

    /// Whether the name of the street has parentheses that are not a known discriminator (see
    /// `get_invalid_parentheses_keys`)
    pub fn has_invalid_parentheses(&self, normalized: &str) -> bool {
        self.invalid_parentheses_keys.contains(normalized)
    }

    /// Hide a street until the session ends, without saving anything
    pub fn postpone(&mut self, normalized: &str) {
        self.postponed.insert(normalized.to_string());
    }

    /// Show again a street hidden by an action of this session, e.g. after its undo
    pub fn unpostpone(&mut self, normalized: &str) {
        self.postponed.remove(normalized);
    }

    fn categories(&self) -> NormalizedCategories {
        let all_normalizeds: HashSet<String> = self
            .all_parsed_streets_by_data_source
            .values()
            .flat_map(|streets| streets.keys().cloned())
            .collect();
        categorize_normalizeds(
            &all_normalizeds,
            &self.all_parsed_streets_by_data_source,
            &self.existing_data,
            false,
        )
    }

    fn summary_of(&self, normalized: &str) -> StreetSummary {
        let sources =
            get_sources_for_normalized(normalized, &self.all_parsed_streets_by_data_source);
        StreetSummary {
            normalized: normalized.to_string(),
            name: find_original_name_with_priority(
                normalized,
                &self.all_parsed_streets_by_data_source,
            )
            .unwrap_or_else(|| normalized.to_string()),
            rqrr_name: self
                .all_parsed_streets_by_data_source
                .get("RQRR")
                .and_then(|streets| streets.get(normalized))
                .map(|street| street.original.clone()),
            // DATA_SOURCES order, so that the abbreviations are always listed in the same order
            sources: DATA_SOURCES
                .iter()
                .filter(|ds| sources.iter().any(|s| s == ds.normal))
                .map(|ds| ds.abbreviation)
                .collect(),
            has_invalid_parentheses: self.has_invalid_parentheses(normalized),
        }
    }

    fn perfect_matches_to_save(&self, categories: &NormalizedCategories) -> Vec<String> {
        categories
            .with_all_sources
            .iter()
            .filter(|normalized| !self.existing_data.has_combined(normalized))
            .cloned()
            .collect()
    }

    /// Validation progress and queue of streets left to validate
    pub fn summary(&self) -> SessionSummary {
        let categories = self.categories();
        let to_iterate: Vec<String> = categories
            .to_iterate
            .iter()
            .filter(|normalized| !self.postponed.contains(*normalized))
            .cloned()
            .collect();
        let to_check = self.summaries(
            categories
                .with_all_sources
                .iter()
                .filter(|normalized| self.is_to_check(normalized)),
        );
        let mut osm_without_discriminator: Vec<String> = to_check
            .iter()
            .filter(|street| self.near_osm_base_keys.contains(&street.normalized))
            .map(|street| street.normalized.clone())
            .collect();
        osm_without_discriminator.sort();
        SessionSummary {
            municipality_code: self.municipality_code,
            perfect_matches_to_save: self.perfect_matches_to_save(&categories).len(),
            osm_mismatched: self.summaries(categories.with_all_sources.iter().filter(
                |normalized| {
                    self.osm_mismatched_keys.contains(*normalized)
                        && !self.is_to_check(normalized)
                        && !self.existing_data.has_validation_actions(normalized)
                },
            )),
            to_check,
            osm_without_discriminator,
            queue: self.summaries(to_iterate.iter()),
            fully_validated: false,
        }
    }

    /// Whether the street must be checked by the user and is not confirmed yet (not combined nor split)
    fn is_to_check(&self, normalized: &str) -> bool {
        self.keys_to_check.contains(normalized)
            && !self.existing_data.has_combined(normalized)
            && !self.existing_data.has_validation_actions(normalized)
    }

    /// Summaries of the streets, sorted by specific
    fn summaries<'a>(&self, normalizeds: impl Iterator<Item = &'a String>) -> Vec<StreetSummary> {
        let normalizeds: Vec<String> = normalizeds.cloned().collect();
        sort_by_specific(&normalizeds, &self.all_parsed_streets_by_data_source)
            .iter()
            .map(|normalized| self.summary_of(normalized))
            .collect()
    }

    /// Save the streets present in all the required sources (keep), as the CLI does at start, after
    /// deleting the perfect matches saved automatically that are now to check, then add their new sources to
    /// the streets already combined (see `ValidationData::add_new_sources`)
    pub async fn save_perfect_matches(&mut self) -> Result<SavedStreets> {
        let keys_to_check: Vec<String> = self.keys_to_check.iter().cloned().collect();
        delete_automatic_combined(
            self.municipality_code,
            &keys_to_check,
            PERFECT_MATCH_DETAILS,
        )
        .await?;
        self.reload().await?;
        let to_save: HashSet<String> = self
            .perfect_matches_to_save(&self.categories())
            .into_iter()
            .collect();
        let perfect_matches = process_perfect_matches(
            &to_save,
            &self.all_parsed_streets_by_data_source,
            &self.all_streets_by_data_source,
            self.municipality_code,
            &self.existing_data,
            &self
                .osm_mismatched_keys
                .union(&self.keys_to_check)
                .cloned()
                .collect(),
        )
        .await?;
        self.reload().await?;
        let with_new_sources = self.data().add_new_sources().await?;
        self.reload().await?;
        Ok(SavedStreets {
            perfect_matches,
            with_new_sources,
        })
    }

    /// Streets whose name in any source contains `query`, among the possible match targets, up to
    /// `MAX_SEARCH_RESULTS`
    pub fn search(&self, query: &str) -> Vec<StreetSummary> {
        search_streets_by_name(
            query,
            &self.all_parsed_streets_by_data_source,
            Some(&self.categories().to_match_with),
            MAX_SEARCH_RESULTS,
        )
        .iter()
        .map(|result| self.summary_of(&result.normalized))
        .collect()
    }

    /// Odonymie Québec names of the street `normalized` (without discriminator), with or without
    /// discriminator, as (normalized, original), sorted: to choose the one of each section when splitting
    pub fn qo_names(&self, normalized: &str) -> Vec<(String, String)> {
        let mut names: Vec<(String, String)> = self
            .all_parsed_streets_by_data_source
            .get("Quebec Odonyms")
            .into_iter()
            .flat_map(|streets| streets.iter())
            .filter(|(_, street)| {
                let base = street.original.split(" (").next().unwrap_or_default();
                street_key(base, self.municipality_code) == normalized
            })
            .map(|(key, street)| (key.clone(), street.original.clone()))
            .collect();
        names.sort();
        names
    }

    /// Distinct discriminators of the Odonymie Québec names of the municipality, to suggest when splitting
    /// a street, sorted. Odonymie Québec has no geometry: all the discriminators of the municipality are
    /// suggested.
    pub fn qo_discriminators(&self) -> Vec<String> {
        let mut discriminators: Vec<String> = self
            .all_parsed_streets_by_data_source
            .get("Quebec Odonyms")
            .into_iter()
            .flat_map(|streets| streets.values())
            .filter_map(|street| street.discriminator.clone())
            .collect();
        discriminators.sort();
        discriminators.dedup();
        discriminators
    }

    /// Everything shown to validate one street
    pub fn street(&self, normalized: &str) -> Result<StreetDetail> {
        let parsed = find_parsed_street(normalized, &self.all_parsed_streets_by_data_source)
            .ok_or_else(|| anyhow!("Unknown street: {normalized}"))?
            .clone();
        let names_by_source = DATA_SOURCES
            .iter()
            .filter_map(|ds| {
                let street = self
                    .all_parsed_streets_by_data_source
                    .get(ds.normal)?
                    .get(normalized)?;
                Some(SourceName {
                    source: ds.abbreviation,
                    name: street.original.clone(),
                })
            })
            .collect();
        let rqa = self.all_streets_by_data_source.rqa.get(normalized);
        let candidates = calculate_potential_matches(
            normalized,
            &self.categories().to_match_with,
            &self.all_parsed_streets_by_data_source,
        )
        .into_iter()
        .take(MAX_CANDIDATES)
        .map(|(candidate, core, global)| Candidate {
            street: self.summary_of(&candidate),
            core_similarity: core,
            global_similarity: global,
        })
        .collect();

        Ok(StreetDetail {
            street: self.summary_of(normalized),
            parsed,
            names_by_source,
            rqa_address_count: rqa.and_then(|street| street.address_count),
            dgeq_address_count: self
                .all_streets_by_data_source
                .dgeq
                .get(normalized)
                .and_then(|street| street.address_count),
            position: rqa.and_then(|street| Some([street.longitude?, street.latitude?])),
            osm_alt_names: get_osm_alt_names(
                normalized,
                &self.all_streets_by_data_source.openstreetmap,
            ),
            combined: self.existing_data.get_combined_street(normalized).cloned(),
            validations: self
                .existing_data
                .get_validations_simplified_for_old_normalized(normalized)
                .cloned()
                .unwrap_or_default(),
            candidates,
        })
    }
}
