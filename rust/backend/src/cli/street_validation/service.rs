//! Street validation actions without terminal I/O, shared by the CLI and the web interface.
//! Each action runs in one transaction.

use anyhow::{anyhow, ensure, Result};
use shared::types::combined_street_validations::CombinedStreetValidation;
use shared::types::parsed_street::ParsedStreet;
use shared::types::{CombinedStreet, CombinedStreetValidationType};
use sqlx::PgConnection;
use std::collections::HashSet;

use crate::cli::street_validation::combine_data_manager::CombinedStreetGroup;
use crate::cli::street_validation::helpers::{find_parsed_street, get_sources_for_normalized};
use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};
use crate::cli::street_validation::street_processing::collect_source_names;
use crate::db::combined::linked_streets::delete_link;
use crate::db::combined::source_links::get_section_ids;
use crate::db::combined::split_streets::{remove_section_segments, set_proposed_section};
use crate::db::combined::streets_crud::{replace_sources, upsert_combined_with_connection};
use crate::db::combined::validations_queries::upsert_validation_with_connection;
use crate::db::get_shared_pool;
use crate::utils::street_names::parse_street;

/// Details of the validation of a perfect match saved automatically
pub const PERFECT_MATCH_DETAILS: &str =
    "Perfect match in RQRR, Property Registry and OpenStreetMap";

/// Details of the validation of a street confirmed by the user
pub const KEEP_DETAILS: &str = "User selected to keep this street name";

/// Validation actions giving the sources of a street to the one it is linked to (see `ValidationData::link` and
/// `ValidationData::edit`)
const GIVING_SOURCES: [&str; 2] = ["replace", "edit"];

/// How a street is linked to another (target) street
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// The street name is wrong and is replaced by the target name
    Replace,
    /// The street name is an alternate name of the target street
    AddAlternate,
}

/// Data of one municipality validation session needed to save actions
pub struct ValidationData<'a> {
    pub municipality_code: i32,
    pub existing_data: &'a CombinedStreetGroup,
    pub all_streets_by_data_source: &'a AllStreetsByDataSource,
    pub all_parsed_streets_by_data_source: &'a AllParsedStreetsByDataSource,
}

/// Source presence flags in the order (PR, QO, OSM, ODA, DGEQ, RQA)
type SourceFlags = (bool, bool, bool, bool, bool, bool);

impl ValidationData<'_> {
    /// Which sources contain this normalized street name
    fn source_flags(&self, normalized: &str) -> SourceFlags {
        let sources =
            get_sources_for_normalized(normalized, self.all_parsed_streets_by_data_source);
        let has = |source: &str| sources.iter().any(|s| s == source);
        (
            has("Property Registry"),
            has("Quebec Odonyms"),
            has("OpenStreetMap"),
            has("Statistics Canada ODA"),
            has("DGEQ"),
            has("RQA"),
        )
    }

    /// Parsed street of a normalized name, from its first source by priority (see `find_parsed_street`)
    fn parsed_street(&self, normalized: &str) -> Result<&ParsedStreet> {
        find_parsed_street(normalized, self.all_parsed_streets_by_data_source)
            .ok_or_else(|| anyhow!("Could not find parsed street for: {normalized}"))
    }

    /// Combined street named after `parsed`, with the source flags and names of `source_normalized`
    pub fn combined_street(
        &self,
        source_normalized: &str,
        parsed: &ParsedStreet,
    ) -> CombinedStreet {
        let (pr, qo, osm, oda, dgeq, rqa) = self.source_flags(source_normalized);
        let (pr_name, osm_name, rqa_name, oda_name, qo_name, dgeq_no) = collect_source_names(
            source_normalized,
            self.all_parsed_streets_by_data_source,
            self.all_streets_by_data_source,
        );
        CombinedStreet::new(parsed)
            .with_sources(pr, qo, osm, oda, dgeq, rqa)
            .with_source_names(
                pr_name.as_deref(),
                osm_name.as_deref(),
                rqa_name.as_deref(),
                oda_name.as_deref(),
                qo_name.as_deref(),
                dgeq_no,
            )
            .with_rqrr_name(
                self.all_parsed_streets_by_data_source
                    .get("RQRR")
                    .and_then(|streets| streets.get(source_normalized))
                    .map(|street| street.original.as_str()),
            )
    }

    /// Add to the streets already combined the sources their name is in and they lack, with the names of these
    /// sources, e.g. OSM once the `official_name` of a street with a discriminator is added there. A source is
    /// never removed. Only the streets gaining a source are written. The sections of a split street are left
    /// as they are: their sources are those linked to them (see `refresh_completeness`).
    /// Returns the number of streets updated
    pub async fn add_new_sources(&self) -> Result<usize> {
        let section_ids = get_section_ids(self.municipality_code).await?;
        let mut tx = get_shared_pool().await.begin().await?;
        let mut updated = 0;
        for (normalized, saved) in &self.existing_data.combined_streets_by_normalized {
            let is_section = saved.id.is_some_and(|id| section_ids.contains(&id));
            let Some(parsed) = self.parsed_street(normalized).ok().filter(|_| !is_section) else {
                continue;
            };
            let current = self.combined_street(normalized, parsed);
            let has_new_source = [
                (saved.is_in_rqrr, current.is_in_rqrr),
                (saved.is_in_pr, current.is_in_pr),
                (saved.is_in_osm, current.is_in_osm),
                (saved.is_in_qo, current.is_in_qo),
                (saved.is_in_oda, current.is_in_oda),
                (saved.is_in_dgeq, current.is_in_dgeq),
                (saved.is_in_rqa, current.is_in_rqa),
            ]
            .iter()
            .any(|(is_saved, is_current)| !is_saved && *is_current);
            if has_new_source {
                let street = saved.clone().with_missing_sources_of(&current);
                upsert_combined_with_connection(&street, &mut tx).await?;
                updated += 1;
            }
        }
        tx.commit().await?;
        Ok(updated)
    }

    /// Validation record of `old_normalized`, related to the sources of `old_normalized`
    fn validation(
        &self,
        action: CombinedStreetValidationType,
        old_normalized: &str,
        new_normalized: Option<&str>,
        combined_street_id: i32,
        details: &str,
    ) -> CombinedStreetValidation {
        let (pr, qo, osm, oda, dgeq, rqa) = self.source_flags(old_normalized);
        CombinedStreetValidation::new(
            action,
            self.municipality_code,
            Some(old_normalized),
            new_normalized,
        )
        .with_related_sources(pr, qo, osm, oda, dgeq, rqa)
        .with_related_rqrr(
            self.all_parsed_streets_by_data_source
                .get("RQRR")
                .is_some_and(|streets| streets.contains_key(old_normalized)),
        )
        .with_action_details(details)
        .with_combined_id(combined_street_id)
    }

    /// Id of the existing combined street, or of a new one created from the sources
    async fn ensure_combined(
        &self,
        normalized: &str,
        conn: &mut PgConnection,
    ) -> Result<(i32, bool)> {
        if let Some(id) = self
            .existing_data
            .get_combined_street(normalized)
            .and_then(|street| street.id)
        {
            return Ok((id, false));
        }
        let street = self.combined_street(normalized, self.parsed_street(normalized)?);
        let (id, _) = upsert_combined_with_connection(&street, conn).await?;
        Ok((id, true))
    }

    /// Keep the street name as is
    /// Returns the combined street id
    pub async fn keep(&self, normalized: &str) -> Result<i32> {
        self.save_on_own_street(normalized, CombinedStreetValidationType::Keep, KEEP_DETAILS)
            .await
    }

    /// Mark the street as proposed or under construction, to recheck in the future
    /// Returns the combined street id
    pub async fn future(&self, normalized: &str) -> Result<i32> {
        self.save_on_own_street(
            normalized,
            CombinedStreetValidationType::Future,
            "Marked as proposed or under construction - recheck in the future",
        )
        .await
    }

    /// Save a perfect match (same normalized name in all the required sources), named `street_name`
    /// Returns the combined street id
    pub async fn perfect_match(&self, normalized: &str, street_name: &str) -> Result<i32> {
        let parsed = parse_street(street_name, self.municipality_code)?;
        let mut tx = get_shared_pool().await.begin().await?;
        let (id, _) =
            upsert_combined_with_connection(&self.combined_street(normalized, &parsed), &mut tx)
                .await?;
        let validation = self.validation(
            CombinedStreetValidationType::Keep,
            normalized,
            None,
            id,
            PERFECT_MATCH_DETAILS,
        );
        upsert_validation_with_connection(&validation, &mut tx).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Split a street in several parts without discriminator, or with a RQRR discriminator that is wrong on some
    /// of its road segments, into one combined street per section, named with the discriminator chosen by the
    /// user (to propose to the RQRR) instead of the RQRR one
    /// `sections`: (discriminator, `identifiant_unique_reseau_routier` of the RQRR road segments,
    /// normalized Odonymie Québec name of the section). The discriminator is also to propose to Odonymie
    /// Québec when its name differs from the section name (spelling, added words or no discriminator).
    /// Returns the combined street ids, an error when the sections are refused (see `check_sections`) or when
    /// the name of a section is already a street of the municipality: the section would take it over, and
    /// undoing the split would delete it
    pub async fn split(
        &self,
        normalized: &str,
        sections: &[(String, Vec<String>, Option<String>)],
    ) -> Result<Vec<i32>> {
        check_sections(sections)?;
        let rqrr = self
            .all_parsed_streets_by_data_source
            .get("RQRR")
            .and_then(|streets| streets.get(normalized))
            .ok_or_else(|| anyhow!("Not in the RQRR: {normalized}"))?;
        let base_name = &rqrr.original;
        // The discriminator of a section replaces the RQRR one, wherever the RQRR writes it, e.g. before the
        // orientation in `Boulevard Dagenais (Fabreville) Ouest`
        let name_without_discriminator = match &rqrr.discriminator {
            Some(discriminator) => base_name.replacen(&format!(" ({discriminator})"), "", 1),
            None => base_name.clone(),
        };
        let mut named_sections = Vec::new();
        for section in sections {
            let name = format!("{name_without_discriminator} ({})", section.0.trim());
            let parsed = parse_street(&name, self.municipality_code)?;
            ensure!(
                !self.existing_data.has_combined(&parsed.normalized),
                "Already a street of the municipality: {name}"
            );
            named_sections.push((name, parsed, section));
        }
        let mut tx = get_shared_pool().await.begin().await?;
        let mut ids = Vec::new();
        for (name, parsed, (_, segment_ids, qo_normalized)) in &named_sections {
            // Only RQRR (the segments of the section) and the chosen Odonymie Québec name are linked to the
            // section now; PR and OSM are computed by `refresh_completeness`
            let qo = qo_normalized.as_ref().and_then(|key| {
                self.all_parsed_streets_by_data_source
                    .get("Quebec Odonyms")
                    .and_then(|streets| streets.get(key))
            });
            let proposed_qo = qo_normalized
                .as_ref()
                .is_some_and(|key| *key != parsed.normalized);
            let mut street = self.combined_street(normalized, parsed).with_sources(
                false,
                qo.is_some(),
                false,
                false,
                false,
                false,
            );
            street.qo_name = qo.map(|street| street.original.clone());
            let (id, _) = upsert_combined_with_connection(&street, &mut tx).await?;
            set_proposed_section(id, segment_ids, proposed_qo, &mut tx).await?;
            let validation = self.validation(
                CombinedStreetValidationType::Keep,
                normalized,
                Some(&parsed.normalized),
                id,
                &format!(
                    "User split in sections: {base_name} -> {name} (discriminator to propose to the RQRR{})",
                    if proposed_qo { " and Odonymie Québec" } else { "" }
                ),
            );
            upsert_validation_with_connection(&validation, &mut tx).await?;
            ids.push(id);
        }
        tx.commit().await?;
        Ok(ids)
    }

    /// Attach RQRR road segments of the street `normalized`, whose discriminator is wrong in the RQRR on them,
    /// to the OSM street `target_normalized` of the same name with another discriminator: they make a section
    /// (see `split`), the combined street of the OSM name, whose discriminator is to propose to the RQRR. The
    /// street `normalized` keeps its other road segments.
    /// `segment_ids`: `identifiant_unique_reseau_routier` of the RQRR road segments
    /// `from_section`: id of the combined street of the section of the split street `normalized` having these
    /// road segments, whose discriminator entered by hand is wrong. They leave it for a section of the same
    /// split street named as in OSM (see `remove_section_segments`).
    /// Returns the combined street id, an error when no road segment is given, when the target is not an OSM
    /// street of the same name with another discriminator, or when it is already a street of the municipality
    pub async fn attach(
        &self,
        normalized: &str,
        target_normalized: &str,
        segment_ids: &[String],
        from_section: Option<i32>,
    ) -> Result<i32> {
        ensure!(!segment_ids.is_empty(), "No road segment to attach");
        let parsed_in = |source: &str, key: &str| {
            self.all_parsed_streets_by_data_source
                .get(source)
                .and_then(|streets| streets.get(key))
        };
        let rqrr = parsed_in("RQRR", normalized)
            .ok_or_else(|| anyhow!("Not in the RQRR: {normalized}"))?;
        let target = parsed_in("OpenStreetMap", target_normalized)
            .ok_or_else(|| anyhow!("Not in OSM: {target_normalized}"))?;
        let without_discriminator = |street: &ParsedStreet| {
            let discriminator = street.discriminator_normalized.as_ref()?;
            street
                .normalized
                .strip_suffix(&format!(" ({discriminator})"))
                .map(String::from)
        };
        let base = without_discriminator(target)
            .ok_or_else(|| anyhow!("Without discriminator: {}", target.original))?;
        ensure!(
            target_normalized != normalized
                && without_discriminator(rqrr).as_deref().unwrap_or(normalized) == base,
            "Not the same street name with another discriminator: {} and {}",
            rqrr.original,
            target.original
        );
        ensure!(
            !self.existing_data.has_combined(target_normalized),
            "Already a street of the municipality: {}",
            target.original
        );
        let mut tx = get_shared_pool().await.begin().await?;
        // As for a split section, only the RQRR is linked now; PR and OSM are computed by `refresh_completeness`
        let street = self
            .combined_street(normalized, target)
            .with_sources(false, false, false, false, false, false);
        let (id, _) = upsert_combined_with_connection(&street, &mut tx).await?;
        set_proposed_section(id, segment_ids, false, &mut tx).await?;
        let validation = match from_section {
            Some(section_id) => {
                remove_section_segments(section_id, segment_ids, &mut tx).await?;
                self.validation(
                    CombinedStreetValidationType::Keep,
                    normalized,
                    Some(target_normalized),
                    id,
                    &format!(
                        "User split in sections: {} -> {} (discriminator to propose to the RQRR)",
                        rqrr.original, target.original
                    ),
                )
            }
            None => self.validation(
                CombinedStreetValidationType::Keep,
                target_normalized,
                None,
                id,
                &format!(
                    "User attached RQRR road segments: {} -> {} (discriminator to propose to the RQRR)",
                    rqrr.original, target.original
                ),
            ),
        };
        upsert_validation_with_connection(&validation, &mut tx).await?;
        tx.commit().await?;
        Ok(id)
    }

    async fn save_on_own_street(
        &self,
        normalized: &str,
        action: CombinedStreetValidationType,
        details: &str,
    ) -> Result<i32> {
        let mut tx = get_shared_pool().await.begin().await?;
        let (id, _) = self.ensure_combined(normalized, &mut tx).await?;
        let validation = self.validation(action, normalized, None, id, details);
        upsert_validation_with_connection(&validation, &mut tx).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Link the street to a target street (replace or add alternate). A target without
    /// combined street is created and kept first.
    /// The target of a replacement is also in the sources of the replaced name, and takes their names for
    /// the sources it is not in itself.
    /// `similarity`: (core, global) similarity percentages, when chosen among potential matches
    /// `via_search`: Whether the target was found with a name search (stored in the details)
    /// Returns the target combined street id
    pub async fn link(
        &self,
        normalized: &str,
        target_normalized: &str,
        kind: LinkKind,
        similarity: Option<(i16, i16)>,
        via_search: bool,
    ) -> Result<i32> {
        let (action, label, base_label) = match kind {
            LinkKind::Replace => (
                CombinedStreetValidationType::Replace,
                "replacement",
                "replacement",
            ),
            LinkKind::AddAlternate => (
                CombinedStreetValidationType::AddAlternate,
                "add alternate",
                "add alternate to",
            ),
        };
        let old_name = &self.parsed_street(normalized)?.original;
        let target_name = &self.parsed_street(target_normalized)?.original;

        let mut tx = get_shared_pool().await.begin().await?;
        let (target_id, created) = self.ensure_combined(target_normalized, &mut tx).await?;
        if kind == LinkKind::Replace {
            // The sources naming the street by the replaced name are sources of the target
            let target_parsed = self.parsed_street(target_normalized)?;
            let target = match self.existing_data.get_combined_street(target_normalized) {
                Some(street) => street.clone(),
                None => self.combined_street(target_normalized, target_parsed),
            };
            let replaced = self.combined_street(normalized, target_parsed);
            upsert_combined_with_connection(&target.with_missing_sources_of(&replaced), &mut tx)
                .await?;
        }
        if created {
            let base_details = if via_search {
                "Created as base street for search match".to_string()
            } else {
                format!("Created as base street for {base_label} match")
            };
            let keep = self.validation(
                CombinedStreetValidationType::Keep,
                target_normalized,
                None,
                target_id,
                &base_details,
            );
            upsert_validation_with_connection(&keep, &mut tx).await?;
        }
        let verb = if via_search {
            "searched and selected"
        } else {
            "selected"
        };
        let validation = self
            .validation(
                action,
                normalized,
                Some(target_normalized),
                target_id,
                &format!("User {verb} {label}: {old_name} -> {target_name}"),
            )
            .with_similarity(similarity.map(|s| s.0), similarity.map(|s| s.1));
        upsert_validation_with_connection(&validation, &mut tx).await?;
        tx.commit().await?;
        Ok(target_id)
    }

    /// Save a manually corrected name for the street
    /// Returns the combined street id, an error when the corrected name is empty, or is the one of another combined
    /// street of the municipality, whose source names would be replaced by those of the corrected street (see `link`
    /// to replace a street by another one). When this other street only comes from the correction of another name, in
    /// no source itself, it takes the sources it lacks. An ignored street of this name is no longer ignored.
    pub async fn edit(&self, normalized: &str, corrected_name: &str) -> Result<i32> {
        let corrected_name = corrected_name.trim();
        ensure!(!corrected_name.is_empty(), "Empty name");
        let corrected = parse_street(corrected_name, self.municipality_code)?;
        let other_street = self
            .existing_data
            .get_combined_street(&corrected.normalized)
            .filter(|street| corrected.normalized != normalized && !street.is_ignored);
        let is_only_a_correction = self.parsed_street(&corrected.normalized).is_err()
            && self
                .existing_data
                .validations_simplified_by_old_normalized
                .values()
                .flatten()
                .any(|validation| {
                    validation.action == CombinedStreetValidationType::Edit.to_str()
                        && validation.new_normalized.as_ref() == Some(&corrected.normalized)
                });
        ensure!(
            other_street.is_none() || is_only_a_correction,
            "Already a street of the municipality: {corrected_name}"
        );
        let old_name = &self.parsed_street(normalized)?.original;

        let mut tx = get_shared_pool().await.begin().await?;
        let edited = self.combined_street(normalized, &corrected);
        let street = match other_street {
            Some(street) => street.clone().with_missing_sources_of(&edited),
            None => edited,
        };
        let (new_id, _) = upsert_combined_with_connection(&street, &mut tx).await?;
        // The validation stays attached to the existing combined street of the old name
        let id = self
            .existing_data
            .get_combined_street(normalized)
            .and_then(|street| street.id)
            .unwrap_or(new_id);
        let validation = self.validation(
            CombinedStreetValidationType::Edit,
            normalized,
            Some(&corrected.normalized),
            id,
            &format!("User manually edited: {old_name} -> {corrected_name}"),
        );
        upsert_validation_with_connection(&validation, &mut tx).await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Undo the link of the street to another name (see `delete_link`). When the street of this other name stays, it
    /// loses the sources it is in by the unlinked name only: not those it is in by its own name, or by the one of
    /// another street corrected to it or replaced by it. The sections of a split street are left as they are: their
    /// sources are those linked to them.
    /// Returns the number of validations deleted
    pub async fn unlink(&self, normalized: &str) -> Result<u64> {
        let section_ids = get_section_ids(self.municipality_code).await?;
        let validations = &self.existing_data.validations_simplified_by_old_normalized;
        let is_unlinked_name = |name: &str| {
            parse_street(name, self.municipality_code)
                .is_ok_and(|street| street.normalized == normalized)
        };
        let unlinked_dgeq = self.all_streets_by_data_source.dgeq.get(normalized);
        let targets: HashSet<&String> = validations
            .get(normalized)
            .into_iter()
            .flatten()
            .filter_map(|validation| validation.new_normalized.as_ref())
            // A correction of the accents only is saved on the street itself, which keeps its sources
            .filter(|target| target.as_str() != normalized)
            .collect();

        let mut tx = get_shared_pool().await.begin().await?;
        let deleted = delete_link(self.municipality_code, normalized, &mut tx).await?;
        for target in targets {
            let Some(street) = self
                .existing_data
                .get_combined_street(target)
                .filter(|street| street.id.is_some_and(|id| !section_ids.contains(&id)))
            else {
                continue;
            };
            let mut street = street.clone().without_sources_named(
                is_unlinked_name,
                unlinked_dgeq.map(|street| street.dgeq_odonym_no_sequence),
            );
            let other_names = validations
                .iter()
                .filter(|(name, validations)| {
                    name.as_str() != normalized
                        && validations.iter().any(|validation| {
                            GIVING_SOURCES.contains(&validation.action.as_str())
                                && validation.new_normalized.as_ref() == Some(target)
                        })
                })
                .map(|(name, _)| name);
            for name in std::iter::once(target).chain(other_names) {
                if let Ok(parsed) = self.parsed_street(name) {
                    street = street.with_missing_sources_of(&self.combined_street(name, parsed));
                }
            }
            replace_sources(&street, &mut tx).await?;
        }
        tx.commit().await?;
        Ok(deleted)
    }
}

/// Refuse the sections of a split street that would be saved wrong: no section, a section without
/// discriminator (its street would be named `Name ()`) or without road segment, two sections with the same
/// discriminator (the second one would replace the road segments of the first one), a road segment in two
/// sections
/// * `sections` - As given to `ValidationData::split`
fn check_sections(sections: &[(String, Vec<String>, Option<String>)]) -> Result<()> {
    ensure!(!sections.is_empty(), "No section to split the street in");
    let mut discriminators = HashSet::new();
    let mut all_segment_ids = HashSet::new();
    for (discriminator, segment_ids, _) in sections {
        let discriminator = discriminator.trim();
        ensure!(!discriminator.is_empty(), "Section without discriminator");
        ensure!(
            discriminators.insert(discriminator.to_lowercase()),
            "Discriminator of several sections: {discriminator}"
        );
        ensure!(
            !segment_ids.is_empty(),
            "Section without road segment: {discriminator}"
        );
        for segment_id in segment_ids {
            ensure!(
                all_segment_ids.insert(segment_id),
                "Road segment in several sections: {segment_id}"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::dgeq::queries::DgeqStreet;
    use std::collections::HashMap;

    const NORMALIZED: &str = "rue des pins";

    /// Session data where NORMALIZED is in the given sources, named "Rue des Pins (<source>)"
    fn data_in_sources(sources: &[&str]) -> (AllStreetsByDataSource, AllParsedStreetsByDataSource) {
        let mut streets = AllStreetsByDataSource {
            property_registry: HashMap::new(),
            quebec_odonyms: HashMap::new(),
            openstreetmap: HashMap::new(),
            stat_can_oda: HashMap::new(),
            dgeq: HashMap::new(),
            rqa: HashMap::new(),
            rqrr: HashMap::new(),
        };
        let mut parsed = AllParsedStreetsByDataSource::new();
        for source in sources {
            let street = ParsedStreet {
                municipality_code: 66023,
                original: format!("Rue des Pins ({source})"),
                normalized: NORMALIZED.to_string(),
                ..Default::default()
            };
            parsed
                .entry(source.to_string())
                .or_default()
                .insert(NORMALIZED.to_string(), street);
            if *source == "DGEQ" {
                let dgeq = DgeqStreet {
                    municipality_code: 66023,
                    street_name: "Rue des Pins".to_string(),
                    dgeq_odonym_no_sequence: 42,
                    address_count: None,
                };
                streets.dgeq.insert(NORMALIZED.to_string(), dgeq);
            }
        }
        (streets, parsed)
    }

    #[test]
    fn test_combined_street_and_validation_use_sources_of_normalized() {
        // (sources, expected flags in the order PR, QO, OSM, ODA, DGEQ, RQA)
        let cases: Vec<(Vec<&str>, SourceFlags)> = vec![
            (vec![], (false, false, false, false, false, false)),
            (
                vec!["Quebec Odonyms"],
                (false, true, false, false, false, false),
            ),
            (
                vec!["Property Registry", "OpenStreetMap", "RQA"],
                (true, false, true, false, false, true),
            ),
            (
                vec!["Statistics Canada ODA", "DGEQ"],
                (false, false, false, true, true, false),
            ),
        ];
        let corrected = parse_street("Rue des Pins Nord", 66023).unwrap();
        for (sources, (pr, qo, osm, oda, dgeq, rqa)) in cases {
            let (streets, parsed) = data_in_sources(&sources);
            let group = CombinedStreetGroup::new(66023);
            let data = ValidationData {
                municipality_code: 66023,
                existing_data: &group,
                all_streets_by_data_source: &streets,
                all_parsed_streets_by_data_source: &parsed,
            };
            let name_in = |source: &str| {
                sources
                    .contains(&source)
                    .then(|| format!("Rue des Pins ({source})"))
            };

            let street = data.combined_street(NORMALIZED, &corrected);
            assert_eq!(street.normalized, corrected.normalized, "{sources:?}");
            assert_eq!(
                (
                    street.is_in_pr,
                    street.is_in_qo,
                    street.is_in_osm,
                    street.is_in_oda,
                    street.is_in_dgeq,
                    street.is_in_rqa
                ),
                (pr, qo, osm, oda, dgeq, rqa),
                "{sources:?}"
            );
            assert_eq!(street.pr_name, name_in("Property Registry"), "{sources:?}");
            assert_eq!(street.qo_name, name_in("Quebec Odonyms"), "{sources:?}");
            assert_eq!(
                street.dgeq_odonym_no_sequence,
                dgeq.then_some(42),
                "{sources:?}"
            );

            let validation = data.validation(
                CombinedStreetValidationType::Keep,
                NORMALIZED,
                None,
                7,
                "details",
            );
            assert_eq!(
                (
                    validation.related_to_pr,
                    validation.related_to_qo,
                    validation.related_to_osm,
                    validation.related_to_oda,
                    validation.related_to_dgeq,
                    validation.related_to_rqa
                ),
                (pr, qo, osm, oda, dgeq, rqa),
                "{sources:?}"
            );
            assert_eq!(validation.combined_street_id, Some(7));
            assert_eq!(validation.old_normalized.as_deref(), Some(NORMALIZED));
        }
    }

    #[tokio::test]
    async fn test_split_refuses_existing_street_name() {
        let (streets, mut parsed) = data_in_sources(&[]);
        let rqrr_street = ParsedStreet {
            municipality_code: 66023,
            original: "Rue des Pins".to_string(),
            normalized: NORMALIZED.to_string(),
            ..Default::default()
        };
        parsed
            .entry("RQRR".to_string())
            .or_default()
            .insert(NORMALIZED.to_string(), rqrr_street);
        let existing = parse_street("Rue des Pins (Fatima)", 66023).unwrap();
        let mut group = CombinedStreetGroup::new(66023);
        group
            .combined_streets_by_normalized
            .insert(existing.normalized, CombinedStreet::default());
        let data = ValidationData {
            municipality_code: 66023,
            existing_data: &group,
            all_streets_by_data_source: &streets,
            all_parsed_streets_by_data_source: &parsed,
        };
        let sections = [
            ("Bassin".to_string(), vec!["a".to_string()], None),
            ("Fatima".to_string(), vec!["b".to_string()], None),
        ];

        let error = data.split(NORMALIZED, &sections).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Already a street of the municipality: Rue des Pins (Fatima)"
        );
    }

    #[test]
    fn test_check_sections() {
        let section = |discriminator: &str, segment_ids: &[&str]| {
            (
                discriminator.to_string(),
                segment_ids.iter().map(|id| id.to_string()).collect(),
                None,
            )
        };
        // (description, sections, expected error, none when accepted)
        let cases = [
            (
                "two sections",
                vec![section("Fatima", &["a", "b"]), section("Bassin", &["c"])],
                None,
            ),
            (
                "no section",
                vec![],
                Some("No section to split the street in"),
            ),
            (
                "blank discriminator",
                vec![section("Fatima", &["a"]), section(" ", &["b"])],
                Some("Section without discriminator"),
            ),
            (
                "same discriminator, whatever the case and the spaces around",
                vec![section("Fatima", &["a"]), section(" fatima ", &["b"])],
                Some("Discriminator of several sections: fatima"),
            ),
            (
                "section without road segment",
                vec![section("Fatima", &["a"]), section("Bassin", &[])],
                Some("Section without road segment: Bassin"),
            ),
            (
                "road segment in two sections",
                vec![section("Fatima", &["a", "b"]), section("Bassin", &["b"])],
                Some("Road segment in several sections: b"),
            ),
        ];
        for (description, sections, expected) in cases {
            assert_eq!(
                check_sections(&sections)
                    .err()
                    .map(|error| error.to_string())
                    .as_deref(),
                expected,
                "{description}"
            );
        }
    }
}
