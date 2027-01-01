//! Simple addresses (civic number without suffix nor unit) of the property registry found with the same civic
//! number on the same street in the RQA, and also in the DGEQ, shown on the map in the address validation,
//! with the other property registry addresses and why they are not combined yet.
//! On a street in sections, a property registry unit uses the section it is linked to (see `source_links`);
//! units of a street in sections without a link are doubtful.

use anyhow::Result;
use serde::Serialize;
use serde_json::{json, Value};
use shared::types::address_validation::pr_matricule;
use shared::types::address_validation::{distance_m, distance_meters};
use sqlx::Row;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::db::combined::address_decisions::{get_pr_address_decisions, AddressAction};
use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
    get_full_dgeq_addresses_view,
};
use crate::db::combined::missing_rqa_units::{missing_units, missing_units_text, rqa_key};
use crate::db::combined::split_streets::{
    rqa_section_join_sql, rqa_section_name_sql, section_name_sql,
};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_street_names_view,
    get_full_pr_used_units_view,
};
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::quebec_municipalities::queries::{
    borough_names, former_municipality_names, get_municipality_by_code,
};
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;
use crate::db::rqa::corrected_units::{
    civic_suffix_sql, decision_sql, invalid_suffix_sql, unit_sql,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;

mod homonyms;
mod ignored;
mod osm;
mod osm_status;
mod osm_tags;
mod pr;
mod rqa;
mod rqa_osm_tags;
mod same_building;
mod sequence;
mod to_validate;

use homonyms::{closest_homonym_keys, farther_homonym_keys, other_homonym_street};
pub(in crate::db) use ignored::set_ignored_decisions;
pub(in crate::db::combined) use ignored::{
    ignore_address, unignore_address, IgnoredReasons, OsmAfterIgnore,
};
use ignored::{ignored_addresses, IgnoredAddresses};
pub(in crate::db) use osm::MAX_OSM_DISTANCE_M;
use osm::{
    accepted_cities, address_postal_names, closest_street_names, in_buildings_with_entrance,
    is_city_to_choose, osm_addresses, osm_cities, osm_match, own_osm_addresses, spaced_key,
    with_distance, OsmDistance, OsmIndex,
};
pub(in crate::db::combined) use osm::{
    osm_street_name_sql, postal_city_names, MAX_UNMOVED_OSM_DISTANCE_M,
};
pub(in crate::db::combined) use osm_status::OsmStatus;
use osm_status::{compare_with_osm, OsmComparison};
use osm_tags::set_osm_tags;
use pr::{
    address_label, expand_ranges, pr_suffix_addresses, set_on_several_streets, CivicRange,
    PrAddress,
};
pub(super) use pr::{pr_addresses, pr_keys, Area};
use rqa::RqaSuffix;
use rqa::{
    accepted_rqa_street_keys, is_ignored_automatically, rqa_in_bounds, set_rqa_candidates,
    sort_keys_by_rqa_distance, sort_units, RqaInBounds,
};
pub(super) use rqa::{all_units, rqa_addresses, RqaAddresses};
use rqa::{with_matricule_keys, PrUnit, RqaPoints, UnitLinks};
pub(in crate::db::combined) use rqa_osm_tags::{rqa_osm_tags, RqaAddress};
use same_building::closest_unit_point;
pub(super) use same_building::merge_building_units;
use sequence::{out_of_sequence, rqa_neighbours, NEIGHBOUR_DISTANCE_M};
pub(in crate::db::combined) use to_validate::addresses_to_process;
pub use to_validate::{get_addresses_to_validate, AddressProblem, AddressToProcess, OpenAddress};

/// Address of a source with the street keys it can match
#[derive(Debug, Clone)]
pub(super) struct KeyedAddress {
    pub(super) keys: Vec<String>,
    pub(super) civic: i32,
    /// No civic suffix, no unit and no civic number range; for the property registry, the units in the numeric civic
    /// letters of a single civic number are simple (see `pr_letter_units`)
    pub(super) simple: bool,
}

/// Whether each (street key, civic number) of a source has only simple addresses
pub(super) type SimpleIndex = HashMap<(String, i32), bool>;

pub(super) fn simple_index(addresses: &[KeyedAddress]) -> SimpleIndex {
    let mut index = SimpleIndex::new();
    for address in addresses {
        for key in &address.keys {
            *index.entry((key.clone(), address.civic)).or_insert(true) &= address.simple;
        }
    }
    index
}

fn only_simple(index: &SimpleIndex, key: &str, civic: i32) -> bool {
    index.get(&(key.to_string(), civic)) == Some(&true)
}

/// Civic suffixes of a source which make distinct addresses (see `separate_suffixes`), uppercase and sorted, by
/// street key and civic number
pub(super) type Suffixes = HashMap<(String, i32), Vec<String>>;

/// Civic suffix of one letter, in uppercase, of an address without unit: the only civic suffix which can make a
/// distinct address (see `separate_suffixes`); none for any other suffix, or with a unit
pub(super) fn letter_suffix(suffix: Option<&str>, has_unit: bool) -> Option<String> {
    suffix
        .filter(|suffix| {
            !has_unit && suffix.len() == 1 && suffix.chars().all(|c| c.is_ascii_alphabetic())
        })
        .map(str::to_ascii_uppercase)
}

/// Civic suffixes of the addresses of a source which make distinct addresses combined automatically: a single
/// letter (1062A), without unit, at a civic number which also has an address without civic suffix on the street
/// (1062). Each one is an address of its own, like another civic number. The other civic suffixes (a fraction, a
/// letter with a unit only, a letter whose civic number has no address without suffix) are validated by hand.
///
/// * `rows` - Street key, civic number, civic suffix and whether it has a unit, of each address of the source
pub(super) fn separate_suffixes<'a>(
    rows: impl Iterator<Item = (&'a str, i32, Option<&'a str>, bool)>,
) -> Suffixes {
    let mut without_suffix: HashSet<(&str, i32)> = HashSet::new();
    let mut letters: Vec<(&str, i32, String)> = Vec::new();
    for (key, civic, suffix, has_unit) in rows {
        if suffix.is_none() {
            without_suffix.insert((key, civic));
        } else if let Some(letter) = letter_suffix(suffix, has_unit) {
            letters.push((key, civic, letter));
        }
    }
    let mut suffixes = Suffixes::new();
    for (key, civic, suffix) in letters {
        if without_suffix.contains(&(key, civic)) {
            suffixes
                .entry((key.to_string(), civic))
                .or_default()
                .push(suffix);
        }
    }
    for letters in suffixes.values_mut() {
        letters.sort();
        letters.dedup();
    }
    suffixes
}

/// Whether the address of a source with this civic suffix and unit is one of the distinct addresses of `suffixes`
/// (see `separate_suffixes`)
pub(super) fn is_separate_suffix(
    suffixes: &Suffixes,
    key: &str,
    civic: i32,
    suffix: Option<&str>,
    has_unit: bool,
) -> bool {
    !has_unit
        && suffix.is_some_and(|suffix| {
            suffixes
                .get(&(key.to_string(), civic))
                .is_some_and(|letters| letters.contains(&suffix.to_ascii_uppercase()))
        })
}

/// RQA address whose civic suffix makes a distinct address (see `separate_suffixes`) at a civic number of a street
fn rqa_suffix<'a>(
    suffixes: &'a rqa::RqaSuffixes,
    key: &str,
    civic: i32,
    suffix: &str,
) -> Option<&'a RqaSuffix> {
    suffixes
        .get(&(key.to_string(), civic))?
        .iter()
        .find(|rqa| rqa.suffix == suffix)
}

/// (Matricule of the unit, civic number) of the property registry units whose addresses at a civic number all have
/// a civic suffix which makes a distinct address (see `PrAddress::distinct_suffix`): the address without civic
/// suffix at this civic number is not in the property registry
fn units_with_only_suffix_addresses(addresses: &[PrAddress]) -> HashSet<(&str, i32)> {
    let mut only_suffixes: HashMap<(&str, i32), bool> = HashMap::new();
    for address in addresses {
        *only_suffixes
            .entry((pr_matricule(&address.id_provinc), address.civic))
            .or_insert(true) &= address.is_pr_suffix_address();
    }
    only_suffixes
        .into_iter()
        .filter_map(|(unit, only)| only.then_some(unit))
        .collect()
}

/// Why a property registry address, or a RQA address (`NotInPr`), is not combined
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Unmatched {
    /// On a street in sections, without a link to a section
    Doubtful,
    /// With a civic suffix or a civic number range in the property registry, or a civic suffix in the RQA
    NotSimple,
    /// Civic number not found on the street in the RQA
    NotInRqa,
    /// The RQA addresses with its civic number on the street are those of other property registry units, by their
    /// matricule (see `UnitLinks::of_other_units`), e.g. the one of a house for the campground with the same civic
    /// number, OSM not having the address on its point: an address the RQA lacks
    RqaOfOtherUnit,
    /// RQA civic suffix neither a letter, a fraction nor a number (e.g. B6), to put in the unit or the suffix by
    /// hand (see `corrected_units`)
    InvalidSuffix,
    /// Its point is closer to another OSM street, while the point of its RQA address is closest to its street: the
    /// point of the property registry unit is on the wrong lot (see `closest_street_keys`)
    PrOnOtherStreet,
    /// RQA address without property registry address with its civic number on its street, nor property registry
    /// unit with this civic number linked by its matricule (e.g. a park): see `rqa_without_pr`
    NotInPr,
    /// Civic numbers of a plain property registry range (see `expand_ranges`) missing in the RQA, to keep by hand
    /// (see `RangeSummary`)
    Range,
    /// Civic number far from those of the RQA addresses of its street around the point of its unit (see `sequence`):
    /// its street name, civic number or point is wrong in the property registry
    CivicOutOfSequence,
    /// Combined automatically but ignored by hand (see `AddressAction::Ignore`): an error seen on the imagery, which
    /// no source tells, e.g. its building no longer exists
    Ignored,
}

/// Civic numbers of an expanded property registry range (see `expand_ranges`) not combined automatically
struct RangeSummary<'a> {
    /// The address at the start of the range, the key of its decisions
    start: PrAddress,
    range: CivicRange,
    /// See `rqa_street_keys`
    street_keys: &'a [String],
    /// Civic numbers missing in the RQA to keep by hand: in the DGEQ or OSM, or the bounds of the range, with
    /// those kept (`AddressAction::Keep`)
    candidates: Vec<Value>,
    /// On a street in sections without a link to a section
    doubtful: bool,
    /// A civic number with a civic suffix or a unit in the RQA or the DGEQ
    suffix_or_unit: bool,
}

impl<'a> RangeSummary<'a> {
    fn new(address: &PrAddress, range: CivicRange, street_keys: &'a [String]) -> Self {
        let mut start = address.clone();
        start.civic = range.start;
        Self {
            start,
            range,
            street_keys,
            candidates: Vec::new(),
            doubtful: false,
            suffix_or_unit: false,
        }
    }

    /// Add a civic number of the range not combined automatically, with why, whether the DGEQ has it (`Some(true)`
    /// when only simple), whether OSM has it and whether it is kept by hand (see `AddressAction::Keep`); a civic
    /// number missing in the RQA is a candidate when in the DGEQ or OSM, a bound of the range or kept
    ///
    /// Returns whether it is kept, to combine.
    fn add(
        &mut self,
        civic: i32,
        reason: Unmatched,
        in_dgeq: Option<bool>,
        in_osm: bool,
        kept: bool,
    ) -> bool {
        match reason {
            Unmatched::Doubtful => {
                self.doubtful = true;
                return false;
            }
            // TODO: civic suffixes and units at a civic number of a range (in the RQA or the DGEQ) are only shown
            // as a warning, to handle later
            _ if reason != Unmatched::NotInRqa || in_dgeq == Some(false) => {
                self.suffix_or_unit = true;
                return false;
            }
            _ => {}
        }
        let sources: Vec<&str> = [
            (in_dgeq == Some(true), "dgeq"),
            (in_osm, "osm"),
            (
                civic == self.range.start || civic == self.range.end,
                "borne_pr",
            ),
        ]
        .into_iter()
        .filter_map(|(found, source)| found.then_some(source))
        .collect();
        if !sources.is_empty() || kept {
            self.candidates.push(json!({
                "numero": civic,
                "sources": sources,
                "conservee": kept,
            }));
        }
        kept
    }

    /// Feature of the range at the start of the range (see `unmatched_feature`): doubtful, or with its candidates
    /// (`candidats`, with their `numero`, `sources` and whether they are kept, `conservee`) and a warning for the
    /// civic suffixes and units (`avertissement_plage`); none when every civic number is combined or is not an address
    fn feature(
        self,
        unmatched_feature: &impl Fn(&PrAddress, &[String], Unmatched) -> Value,
    ) -> Option<Value> {
        if self.doubtful {
            return Some(unmatched_feature(
                &self.start,
                self.street_keys,
                Unmatched::Doubtful,
            ));
        }
        if self.candidates.is_empty() && !self.suffix_or_unit {
            return None;
        }
        let mut feature = unmatched_feature(&self.start, self.street_keys, Unmatched::Range);
        feature["properties"]["candidats"] = json!(self.candidates);
        feature["properties"]["avertissement_plage"] =
            json!(self.suffix_or_unit.then_some("suffixe_unite"));
        Some(feature)
    }
}

/// Smallest distance, in metres, between the property registry and RQA points of an address for one of them to be on
/// the wrong lot (see `Unmatched::PrOnOtherStreet`): closer, both are on the same lot, only on each side of the line
/// halfway between two streets (e.g. near a corner, 4 to 8 m apart in Grosse-Île)
pub(in crate::db::combined) const MIN_WRONG_LOT_DISTANCE_M: f64 = 10.0;

/// Point of an address on the wrong lot: closer to another OSM street than to the street of the address, while the
/// other point is closest to it, more than `MIN_WRONG_LOT_DISTANCE_M` apart
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrongLot {
    /// The point of the property registry unit, unless on its entrance (see `PrAddress::entrance_aligned`) or moved by
    /// hand: not combined (see `Unmatched::PrOnOtherStreet`)
    Pr,
    /// The point of the RQA address: combined on the right point of the unit, the RQA point to report
    Rqa,
}

/// Action of the decision on a RQA address accepted without property registry address (see
/// `AddressAction::AcceptWithoutPr`)
const ACCEPT_WITHOUT_PR: &str = "accept_without_pr";

/// Whether a combined address is on the map at the point of its OSM address rather than at the one of its
/// property registry unit (see `point_of`): a RQA address accepted without property registry address, whose RQA
/// point is not on its door, or a civic number of an expanded range (see `expand_ranges`) or a property registry
/// address with a civic suffix (see `PrAddress::is_pr_suffix_address`), the property registry having a single point
/// for the civic numbers of the range or the civic suffixes of the unit, each one on its own door in OSM, as for a
/// unit with addresses on several streets (see `set_on_several_streets`); or the address of several units of a
/// building (see `merge_building_units`), which can be on several points
///
/// * `place_confirmed` - See `OsmComparison::place_confirmed`: its OSM address is not at the point of its unit either
fn is_on_osm_point(address: &PrAddress, place_confirmed: bool) -> bool {
    place_confirmed
        || address.rqa_id.is_some()
        || address.expanded_range().is_some()
        || address.is_pr_suffix_address()
        || address.on_several_streets
        || !address.other_units.is_empty()
}

/// Point of a combined address on the map: the point of its property registry unit, or the point of the OSM
/// address it is on for a RQA address accepted without property registry address (see
/// `MAX_UNMOVED_OSM_DISTANCE_M`) and for a civic number of an expanded range (see `is_on_osm_point`); else its
/// point moved by hand, else its RQA point
///
/// * `on_osm_point` - Its OSM address when it is on its point, none when absent or to correct
/// * `place_confirmed` - See `is_on_osm_point`
fn point_of(
    address: &PrAddress,
    on_osm_point: Option<OsmDistance>,
    place_confirmed: bool,
) -> [f64; 2] {
    match on_osm_point {
        Some((osm, _)) if is_on_osm_point(address, place_confirmed) => [osm.lon, osm.lat],
        _ => [address.lon, address.lat],
    }
}

/// Tell whether a combined address is on the approximate point of its unit (see `get_matched_addresses_geojson`)
///
/// * `is_on_unit_point` - Whether the address is shown on the point of its unit
fn set_approximation(feature: &mut Value, address: &PrAddress, is_on_unit_point: bool) {
    let approximation = address.approximation.filter(|_| is_on_unit_point);
    feature["properties"]["approximatif"] = json!(approximation.is_some());
    feature["properties"]["erreur_max_m"] =
        json!(approximation.and_then(|approximation| approximation.max_error_m));
}

/// Set the other units of the building of an address, merged with it (see `merge_building_units`), on its feature:
/// among the units with the same address (`id_provinc_meme_adresse`), and those moved with it
/// (`id_provinc_meme_batiment`), with whether their doors are to check (`portes_a_verifier`)
fn set_other_units(feature: &mut Value, address: &PrAddress) {
    if address.other_units.is_empty() {
        return;
    }
    let ids = json!(address.unit_ids().skip(1).collect::<Vec<_>>());
    feature["properties"]["id_provinc_meme_adresse"] = ids.clone();
    feature["properties"]["id_provinc_meme_batiment"] = ids;
    feature["properties"]["portes_a_verifier"] = json!(address.doors_to_check);
}

/// Whether the RQA point of a civic number on a street is farther than `NEIGHBOUR_DISTANCE_M` from a point (see
/// `sequence`)
fn far_rqa_point(rqa_points: &RqaPoints, key: &str, civic: i32, (lon, lat): (f64, f64)) -> bool {
    rqa_points
        .get(&(key.to_string(), civic))
        .is_some_and(|&(rqa_lon, rqa_lat)| {
            distance_meters(lat, lon, rqa_lat, rqa_lon) > NEIGHBOUR_DISTANCE_M
        })
}

/// Key of a point in a map, its coordinates being floats
fn point_key((lon, lat): (f64, f64)) -> (u64, u64) {
    (lon.to_bits(), lat.to_bits())
}

/// Street key of the name (without discriminator, as an OSM `name`) of the closest named OSM street to each point
/// (see `point_key`), none for a point without OSM street
async fn closest_street_keys(
    code: i32,
    points: impl Iterator<Item = (f64, f64)>,
) -> Result<HashMap<(u64, u64), String>> {
    let mut points: Vec<(f64, f64)> = points.collect();
    points.sort_by_key(|&point| point_key(point));
    points.dedup_by_key(|point| point_key(*point));
    let names = closest_street_names(code, &points).await?;
    // Parsing a street name is costly: one key per distinct name
    let mut keys: HashMap<String, String> = HashMap::new();
    Ok(points
        .iter()
        .zip(names)
        .filter_map(|(&point, name)| {
            let key = keys
                .entry(name?)
                .or_insert_with_key(|name| street_key(name, code))
                .clone();
            Some((point_key(point), key))
        })
        .collect())
}

/// Former municipality and borough of each point (see `point_key`), none for a point outside the former
/// municipalities or the boroughs (see `former_municipality_names` and `borough_names`)
async fn former_municipalities_and_boroughs(
    code: i32,
    points: impl Iterator<Item = (f64, f64)>,
) -> Result<[HashMap<(u64, u64), String>; 2]> {
    let mut points: Vec<(f64, f64)> = points.collect();
    points.sort_by_key(|&point| point_key(point));
    points.dedup_by_key(|point| point_key(*point));
    let by_point = |names: Vec<Option<String>>| {
        let points = points.iter().map(|&point| point_key(point));
        let named = points.zip(names);
        named
            .filter_map(|(point, name)| Some((point, name?)))
            .collect()
    };
    Ok([
        by_point(former_municipality_names(code, &points).await?),
        by_point(borough_names(code, &points).await?),
    ])
}

/// (Street key, civic number) of the RQA addresses with an invalid civic suffix to validate
pub(super) type ToValidate = HashSet<(String, i32)>;

/// Street keys on which the RQA street of a property registry address not combined is looked for (see `rqa_key`):
/// the keys it is matched on, which can be those of the RQA addresses of its matricule on a street named otherwise
/// in the RQA (see `with_matricule_keys`); without any, the keys of its street name, those of an address on a
/// street in sections without a link. The keys of its street name are not those of an address matched on a
/// section: its civic number on another section of the street is another address (106 Route 199 in
/// Havre-aux-Maisons and in Grande-Entrée).
fn rqa_street_keys(keyed: &KeyedAddress, name_keys: &[String]) -> Vec<String> {
    if keyed.keys.is_empty() {
        name_keys.to_vec()
    } else {
        keyed.keys.clone()
    }
}

/// Street key of a property registry address matched in the RQA, with whether the DGEQ has it too, else why it
/// is not matched. The DGEQ has no discriminator: it is matched on the key of the name without discriminator.
fn match_address(
    address: &KeyedAddress,
    pr: &SimpleIndex,
    rqa: &SimpleIndex,
    rqa_to_validate: &ToValidate,
    dgeq: &SimpleIndex,
    base_keys: &HashMap<String, String>,
) -> Result<(String, bool), Unmatched> {
    if address.keys.is_empty() {
        return Err(Unmatched::Doubtful);
    }
    if !address.simple {
        return Err(Unmatched::NotSimple);
    }
    if address
        .keys
        .iter()
        .any(|key| rqa_to_validate.contains(&(key.clone(), address.civic)))
    {
        return Err(Unmatched::InvalidSuffix);
    }
    let Some(key) = address
        .keys
        .iter()
        .find(|key| only_simple(pr, key, address.civic) && only_simple(rqa, key, address.civic))
    else {
        let in_rqa = address
            .keys
            .iter()
            .any(|key| rqa.contains_key(&(key.clone(), address.civic)));
        return Err(if in_rqa {
            Unmatched::NotSimple
        } else {
            Unmatched::NotInRqa
        });
    };
    let base = base_keys.get(key).unwrap_or(key);
    Ok((key.clone(), only_simple(dgeq, base, address.civic)))
}

/// Addresses of the property registry units in the bounds (west, south, east, north), as a GeoJSON
/// FeatureCollection of the unit points with `combinee`. The matched simple addresses have the civic number, the
/// RQA street name, the corrected (homogenized) name of its combined street (`rue`), the RQA units at this
/// civic number at the same point, with the property registry units in the numeric civic letters missing in the RQA
/// but in OSM, OSM being the source of truth (`unites`, comma separated, combined on the property registry point;
/// the property registry units missing in the RQA in `unites_manquantes_rqa`, reported with `signalee`; a unit
/// with its own point, `Étalement Horizontal`, is a combined address on its RQA point), the municipality `code`, `dgeq`, `logements`
/// (whether the unit has dwellings) and the distance to the RQA point in meters (`distance_rqa_m`). The others
/// have the civic number, the property registry street name, the RQA street name with this civic number on
/// the same street (`odonyme_rqa`), the units in the numeric civic letters (`unites_pr`) with those missing in
/// the RQA (`unites_manquantes_rqa`, see `missing_rqa_units`), `dgeq`, the municipality `code`, why they are not
/// combined (`raison`, see `Unmatched`) and the decision taken by hand (`decision`: `ignore` or `postpone`, with
/// `raison_decision`; an ignored address one of whose sources changed since is to validate again, `a_revalider`,
/// with these sources in `sources_modifiees`, see `ignored`) and whether it is reported to the RQA (`signalee`) or
/// the MAMH (`signalee_mamh`, also on a
/// combined address). A combined address on its property registry point
/// also has its OSM address with the same civic number and street, its entrance when it has one (`osm_id`,
/// `osm_type`: node, way or relation, `osm_entree` and `distance_osm_m`; see `osm_match`): `osm` is `rue_a_valider` when its combined street is not complete (the streets are validated
/// first), otherwise `doublon_osm` when several OSM points have the address without entrance (`osm_doublons`),
/// `presente` within `MAX_OSM_DISTANCE_M` (at any distance for a civic number of an expanded range with one of
/// its civic numbers within it, or at a place confirmed by hand, see
/// `AddressAction::ConfirmOsmPlace`, or on the OSM address accepted by hand, `osm_accepte`, see
/// `AddressAction::AcceptOsmButUpdatePr`, with its reason `raison_osm_accepte`, the decision and its reason, the decision key being `id_provinc`, `numero` and the
/// property registry street name `odonyme_pr`) with the whole address, `a_completer` within it with a missing address tag
/// (`osm_tags_manquants`), another postal code (`osm_code_postal`) than those of the RQA (`code_postal`, none nor
/// expected in OSM with `code_postal_inexistant`, see `AddressAction::NoPostalCode`), another
/// city (`osm_ville`, a typo of `osm_ville_corrigee` or not one of the names accepted: `ville`, then the Canada
/// Post names of `villes`, see `osm_cities`; `ville_a_choisir`, its Canada Post names, when the discriminator of
/// its street is not one of them, see `is_city_to_choose`), another former municipality
/// (`osm_ancienne_municipalite`) than `ancienne_municipalite` or another borough (`osm_arrondissement`) than
/// `arrondissement` (see `former_municipalities_and_boroughs`), `a_corriger` farther, `autre_section` when only on
/// another section of the street within `MAX_OTHER_SECTION_DISTANCE_M` (the `official_name` of its OSM street has
/// another discriminator), or `absente`, with
/// `ajout_osm`: `porte` when it is in an OSM building having an entrance (placed on the entrance in the iD
/// editor), otherwise `noeud` (added as a node). An OSM address accepted as it is by hand, unchanged in OSM
/// since (see `AddressAction::ForceOsm`), is `presente` whatever its differences, or `a_completer` when missing
/// address tags have a known value (`osm_tags_a_ajouter`), with in `osm_force` the status it would have otherwise and
/// in `raison_osm_force` its optional reason. The other OSM elements with the address of a combined address on its
/// point or accepted, e.g. the points of interest behind its door, are in `osm_autres_elements` when their address
/// tags are to complete or correct (see `other_elements`); with an entrance among them, another door of its building,
/// it is `a_completer`. A plain property registry civic number range is expanded in its
/// civic numbers (see `expand_ranges`), each one combined when in the RQA; the others in the DGEQ or OSM, its
/// bounds and those kept by hand are the candidates of a single feature of the range (see `RangeSummary`), a kept
/// one being combined. A range not expanded has `avertissement_plage` (`suffixe_unite` or `trop_longue`).
/// An address whose property registry point is on the wrong lot (see `WrongLot`) is not combined (see
/// `Unmatched::PrOnOtherStreet`), with the id of the RQA address whose point was compared (`rqa_comparee`), unless
/// this address is accepted by hand (`rqa_accepte`, see `AddressAction::AcceptRqa`); one whose RQA point is on the wrong lot is combined, with `rqa_autre_terrain`.
/// An address whose civic number has RQA addresses of other units only, by their matricule (see
/// `Unmatched::RqaOfOtherUnit`), is not combined, unless kept by hand (see `AddressAction::Keep`). In the building of
/// one of these units, or with the address in OSM on its point, it has no feature of its own: its unit is in
/// `id_provinc_meme_adresse` of the combined address of the other unit (see `UnitLinks::same_address_unit`).
/// The units of a building with the same civic number (e.g. its condominiums) have a single address (see
/// `merge_building_units`), on its OSM address or on the closest unit to it, with the other units in
/// `id_provinc_meme_adresse` and `id_provinc_meme_batiment`: `unites` are the RQA units, the apartment numbers of
/// the property registry missing in the RQA being in `unites_manquantes_rqa`.
/// An address whose civic number is out of the sequence of its street (see `sequence`) is not combined, with the
/// RQA street name of the suggested street (`rue_suggeree`), unless accepted by hand (see
/// `AddressAction::AcceptOutOfSequence`).
/// A RQA address accepted without property registry address (`identifiant_unique_adresse`, see
/// `PrAddress::from_rqa`) is on its RQA point, or on the point moved by hand on its door (`deplacee`, see
/// `move_rqa_address`); it is in OSM on its point within `MAX_UNMOVED_OSM_DISTANCE_M` of its RQA point (to check
/// from `UNMOVED_OSM_WARNING_DISTANCE_M`, `osm_a_verifier`) or `MAX_OSM_DISTANCE_M` of its moved point, and then on
/// the map at its OSM point (see `point_of`), with the point of its OSM address in `osm_lon` and `osm_lat`.
/// A civic number of an expanded range in OSM is on the map at its OSM point too, the range having a single point
/// in the property registry: its point cannot be moved by hand (`deplacable`). So is an address of a unit with
/// addresses on several streets (`plusieurs_rues`, see `set_on_several_streets`): missing from OSM, it is to add there
/// by hand, the point of the unit not telling which one of its addresses it is the door of.
/// With a civic suffix of one letter and no unit (`suffixe`, see `letter_suffix`), it is a distinct combined address
/// (1B), in OSM with its suffix in the housenumber, whatever the other RQA addresses at its civic number.
/// The point of an address can be moved by hand (`deplacable`): the one of a property registry unit, and of the units
/// of its building with the same address (`id_provinc_meme_batiment`), is then corrected in the reference property
/// registry, or on its moved point (`deplacee`) on a copy of it (see `move_pr_address`). A combined address shown on
/// the point of its property registry unit or on its RQA point has `a_placer` until this point is moved by hand on its
/// door (see `PrAddress::to_place`). One whose point is not the one of a unit has `point_hors_role`: a RQA address
/// accepted without property registry address, or with a civic suffix on its own point, moved by hand or not. Missing
/// from OSM, it is to add there by hand. The address tags of its OSM element are in `etiquettes_osm`, null for an address
/// not combined (see `osm_tags`). A combined address on the approximate point of its unit has `approximatif`, and the
/// largest distance to the right point, in metres, in `erreur_max_m`, null when unknown.
pub async fn get_matched_addresses_geojson(bounds: [f64; 4]) -> Result<Value> {
    let features = matched_features(Area::Bounds(bounds, None)).await?;
    Ok(json!({ "type": "FeatureCollection", "features": features }))
}

/// Addresses of the property registry units of a whole municipality, whatever the map view, as the GeoJSON
/// FeatureCollection of `get_matched_addresses_geojson`, e.g. to copy all its addresses to add in OSM. All the
/// addresses of the municipality are matched: long in a large one.
pub async fn get_municipality_addresses_geojson(municipality_code: i32) -> Result<Value> {
    let features = matched_features(Area::Municipality(municipality_code)).await?;
    Ok(json!({ "type": "FeatureCollection", "features": features }))
}

/// Features of the addresses of the area (see `get_matched_addresses_geojson`): those of a whole municipality, or
/// of the units and RQA addresses in the bounds
async fn matched_features(area: Area) -> Result<Vec<Value>> {
    let mut features = Vec::new();
    for (code, addresses) in pr_addresses(area).await? {
        let mut addresses = expand_ranges(addresses);
        let decisions = get_pr_address_decisions(code).await?;
        let ignored = ignored_addresses(code).await?;
        // On a copy of the property registry, a unit moved by hand is on its moved point, with all its addresses
        // (see `move_pr_address`)
        let moved_units: HashMap<&String, (f64, f64)> = decisions
            .iter()
            .filter_map(|((id, _, _), decision)| Some((id, decision.moved?)))
            .collect();
        if !moved_units.is_empty() {
            for address in &mut addresses {
                if let Some(&(lon, lat)) = moved_units.get(&address.id_provinc) {
                    (address.lon, address.lat, address.moved) = (lon, lat, true);
                    address.approximation = None;
                }
            }
        }
        // The RQA addresses of the view accepted without property registry address are combined like property
        // registry addresses at their RQA point, the others without property registry address are not combined
        // So is a RQA address without civic suffix nor unit whose unit has only addresses with a civic suffix at
        // its civic number in the property registry (310 of the unit of 310-B): the property registry has no
        // address for it
        let only_suffixes = units_with_only_suffix_addresses(&addresses);
        let (accepted, rqa_view): (Vec<RqaInBounds>, Vec<RqaInBounds>) = rqa_in_bounds(code, area)
            .await?
            .into_iter()
            .partition(|rqa| match rqa.decision.as_deref() {
                Some(decision) => decision == ACCEPT_WITHOUT_PR,
                None => {
                    rqa.plain
                        && !rqa.revalidate
                        && rqa.matricule.as_deref().is_some_and(|matricule| {
                            only_suffixes.contains(&(matricule, rqa.civic))
                        })
                }
            });
        // Decision on each RQA address accepted without property registry address, by its RQA id
        let accepted_by_id: HashMap<&str, &RqaInBounds> =
            accepted.iter().map(|rqa| (rqa.id.as_str(), rqa)).collect();
        // An accepted civic suffix whose civic number is accepted too is combined with it (see `separate_suffixes`)
        let accepted_civics: HashSet<(&str, i32)> = accepted
            .iter()
            .filter(|rqa| rqa.letter_suffix.is_none())
            .map(|rqa| (rqa.name.as_str(), rqa.civic))
            .collect();
        // The RQA address of a property registry address accepted by hand on another street name (see
        // `AddressAction::AcceptRqaStreet`) is combined with it: not an address of its own, even accepted without
        // property registry address before
        let combined_with_pr: HashSet<&String> = decisions
            .values()
            .filter(|d| d.action == Some(AddressAction::AcceptRqaStreet))
            .filter_map(|d| d.accepted_rqa_id.as_ref())
            .collect();
        addresses = merge_building_units(addresses, &decisions);
        set_on_several_streets(&mut addresses);
        addresses.extend(
            accepted
                .iter()
                .filter(|rqa| !combined_with_pr.contains(&rqa.id))
                .filter(|rqa| {
                    rqa.letter_suffix.is_none()
                        || !accepted_civics.contains(&(rqa.name.as_str(), rqa.civic))
                })
                .map(|rqa| {
                    let point = (rqa.lon, rqa.lat);
                    let suffix = rqa.letter_suffix.as_deref();
                    PrAddress::from_rqa(&rqa.id, rqa.civic, suffix, &rqa.name, point, rqa.moved)
                }),
        );
        let (mut pr, mut name_keys): (Vec<KeyedAddress>, Vec<Vec<String>>) = addresses
            .iter()
            .zip(pr_keys(code, &addresses).await?)
            .map(|(address, (keys, name_keys))| {
                // A RQA address on the key of its RQA street name, not a property registry one
                let (keys, name_keys) = match address.rqa_id {
                    Some(_) => {
                        let key = vec![street_key(&address.street_name, code)];
                        (key.clone(), key)
                    }
                    None => (keys, name_keys),
                };
                let keyed = KeyedAddress {
                    keys,
                    civic: address.civic,
                    simple: address.simple,
                };
                (keyed, name_keys)
            })
            .unzip();
        let civics: Vec<i32> = pr.iter().map(|a| a.civic).collect();
        let RqaAddresses {
            addresses: rqa,
            names: rqa_names,
            points: rqa_points,
            point_ids: rqa_point_ids,
            units: rqa_units,
            horizontal_units,
            postal_codes,
            without_postal_code,
            with_confirmed_osm_place,
            to_validate: rqa_to_validate,
            keys_by_unit,
            without_matricule,
            without_unit: rqa_plain,
            suffixes: rqa_suffixes,
        } = rqa_addresses(code, &civics, &pr_suffix_addresses(&addresses)).await?;
        let rqa_index = simple_index(&rqa);
        // (Street key, civic number) of the RQA addresses without civic suffix nor unit
        let rqa_without_unit: HashSet<(String, i32)> = rqa
            .iter()
            .filter(|rqa| rqa.simple)
            .flat_map(|rqa| rqa.keys.iter().map(|key| (key.clone(), rqa.civic)))
            .collect();
        let farther_homonyms = farther_homonym_keys(
            code,
            &addresses
                .iter()
                .zip(&pr)
                .map(|(address, keyed)| ((address.lon, address.lat), keyed.keys.as_slice()))
                .collect::<Vec<_>>(),
        )
        .await?;
        for (((address, keyed), name_keys), farther) in addresses
            .iter()
            .zip(pr.iter_mut())
            .zip(&mut name_keys)
            .zip(&farther_homonyms)
        {
            // On its closest homonym street only (see `homonyms`)
            keyed.keys.retain(|key| !farther.contains(key));
            name_keys.retain(|key| !farther.contains(key));
            let point = (address.lon, address.lat);
            sort_keys_by_rqa_distance(&mut keyed.keys, address.civic, point, &rqa_points);
            sort_keys_by_rqa_distance(name_keys, address.civic, point, &rqa_points);
            let matricule_keys = address
                .unit_ids()
                .find_map(|id| keys_by_unit.get(&(pr_matricule(id).to_string(), address.civic)));
            keyed.keys =
                with_matricule_keys(&keyed.keys, address.civic, &rqa_index, matricule_keys);
        }
        // The RQA address on another street name accepted by hand for a property registry address (see
        // `AddressAction::AcceptRqaStreet`): the address is on its street
        let accepted_streets = accepted_rqa_street_keys(
            code,
            &decisions
                .values()
                .filter(|d| d.action == Some(AddressAction::AcceptRqaStreet))
                .filter_map(|d| d.accepted_rqa_id.as_ref())
                .collect::<Vec<_>>(),
        )
        .await?;
        for (address, keyed) in addresses.iter().zip(pr.iter_mut()) {
            let decision = decisions.get(&(
                address.id_provinc.clone(),
                address.civic,
                address.street_name.clone(),
            ));
            if let Some(key) = decision
                .filter(|d| d.action == Some(AddressAction::AcceptRqaStreet))
                .and_then(|d| d.accepted_rqa_id.as_ref())
                .and_then(|id| accepted_streets.get(id))
            {
                keyed.keys = vec![key.clone()];
            }
        }
        let (corrected, complete) = combined_names(code, &rqa_names).await?;
        let (dgeq, dgeq_suffixes) = dgeq_addresses(code, &civics).await?;
        let (pr_index, rqa, dgeq) = (simple_index(&pr), rqa_index, simple_index(&dgeq));
        // With the civic numbers of the RQA addresses without property registry address, ignored automatically
        // when not in OSM (see `rqa_without_pr`)
        let osm_civics: Vec<i32> = civics
            .iter()
            .copied()
            .chain(rqa_view.iter().map(|rqa| rqa.civic))
            .collect();
        let osm = osm_addresses(code, &osm_civics).await?;
        // The units of a building can be on several points: their address is on the closest one to its OSM address
        for (address, keyed) in addresses.iter_mut().zip(&pr) {
            let osm_points = keyed
                .keys
                .iter()
                .filter_map(|key| osm.by_key.get(&(key.clone(), address.civic)))
                .flatten()
                .map(|osm| (osm.lon, osm.lat));
            let (point, on_door, approximation) = closest_unit_point(address, osm_points);
            (address.lon, address.lat) = point;
            address.approximation = approximation;
            address.to_place = !on_door;
        }
        let unit_links = UnitLinks::new(&addresses, &keys_by_unit, &without_matricule);
        let municipality_name = get_municipality_by_code(code)
            .await?
            .map(|m| m.name)
            .unwrap_or_default();
        let postal_names =
            postal_city_names(&postal_codes.values().flatten().collect::<Vec<_>>()).await?;
        // Index in `features` and point of the combined addresses not in OSM, to tell how to add them
        let mut not_in_osm: Vec<(usize, (f64, f64))> = Vec::new();
        let base_keys: HashMap<String, String> = rqa_names
            .iter()
            .map(|name| {
                let base = name.split(" (").next().unwrap_or(name);
                (street_key(name, code), street_key(base, code))
            })
            .collect();
        let names_by_key: HashMap<String, &String> = rqa_names
            .iter()
            .map(|name| (street_key(name, code), name))
            .collect();
        let closest_streets = closest_street_keys(
            code,
            addresses
                .iter()
                .filter(|address| address.in_bounds)
                .map(|address| (address.lon, address.lat))
                .chain(rqa_points.values().copied()),
        )
        .await?;
        // At the points of the units, and at those of the civic suffixes on their own point
        let [former_municipalities, boroughs] = former_municipalities_and_boroughs(
            code,
            addresses
                .iter()
                .filter(|address| address.in_bounds)
                .map(|address| (address.lon, address.lat))
                .chain(
                    rqa_suffixes
                        .values()
                        .flatten()
                        .filter_map(|rqa| rqa.moved.or(rqa.own_point)),
                ),
        )
        .await?;
        // RQA addresses around the points of the units with a RQA point of their civic number on one of their streets
        // farther than `NEIGHBOUR_DISTANCE_M`, the only ones which can be out of sequence (see `sequence`)
        let mut far_points: Vec<(f64, f64)> = addresses
            .iter()
            .zip(&pr)
            .filter(|(address, keyed)| {
                address.in_bounds
                    && keyed.keys.iter().any(|key| {
                        far_rqa_point(&rqa_points, key, address.civic, (address.lon, address.lat))
                    })
            })
            .map(|(address, _)| (address.lon, address.lat))
            .collect();
        far_points.sort_by_key(|&point| point_key(point));
        far_points.dedup_by_key(|point| point_key(*point));
        let neighbours: HashMap<(u64, u64), Vec<sequence::Neighbour>> = far_points
            .iter()
            .map(|&point| point_key(point))
            .zip(rqa_neighbours(code, &far_points).await?)
            .collect();
        // Feature of a property registry address not combined, with why (see `Unmatched`) and its decision
        let unmatched_feature = |address: &PrAddress, street_keys: &[String], reason: Unmatched| {
            let decision = decisions.get(&(
                address.id_provinc.clone(),
                address.civic,
                address.street_name.clone(),
            ));
            let ignored = ignored.find(&address.street_name, street_keys, address.civic);
            let rqa_key = rqa_key(street_keys, address.civic, &rqa);
            let rqa_name = rqa_key.and_then(|key| names_by_key.get(key));
            let missing_units = rqa_key.map(|key| {
                missing_units(
                    &address.letter_units,
                    all_units(&rqa_units, &horizontal_units, &(key.clone(), address.civic))
                        .as_ref(),
                )
            });
            let in_dgeq = street_keys.iter().any(|key| {
                let base = base_keys.get(key).unwrap_or(key);
                dgeq.contains_key(&(base.clone(), address.civic))
            });
            let mut feature = json!({
                "type": "Feature",
                "properties": {
                    "combinee": false,
                    "raison": reason,
                    "decision": match ignored {
                        Some(ignored) if !ignored.to_revalidate() => Some(AddressAction::Ignore),
                        _ => decision.and_then(|d| d.action),
                    },
                    "a_revalider": decision.is_some_and(|d| d.revalidate)
                        || ignored.is_some_and(|ignored| ignored.to_revalidate()),
                    "sources_modifiees": ignored
                        .filter(|ignored| ignored.to_revalidate())
                        .map(|ignored| &ignored.changed_sources),
                    "signalee": decision.is_some_and(|d| d.report),
                    "signalee_mamh": decision.is_some_and(|d| d.report_mamh),
                    "raison_signalement": decision.and_then(|d| d.report_reason.as_ref()),
                    "raison_signalement_mamh": decision.and_then(|d| d.report_mamh_reason.as_ref()),
                    "raison_decision": ignored
                        .and_then(|ignored| ignored.reason.as_ref())
                        .or(decision.and_then(|d| d.reason.as_ref())),
                    "numero": address.civic,
                    "etiquette": address_label(address),
                    "odonyme": address.street_name,
                    "odonyme_rqa": rqa_name,
                    // RQA name of its street when it is matched on one street only, e.g. its section, without its
                    // civic number in the RQA
                    "odonyme_section": match street_keys {
                        [key] if rqa_name.is_none() => names_by_key.get(key),
                        _ => None,
                    },
                    "unites_pr": match address.letter_units.as_slice() {
                        [] => None,
                        [unit] => Some(unit.clone()),
                        // Apartment numbers are not consecutive
                        units if address.apartment.is_some() => {
                            Some(missing_units_text(units.len(), units))
                        }
                        [first, .., last] => Some(format!("{first} à {last}")),
                    },
                    "unites_manquantes_rqa": missing_units
                        .filter(|units| !units.is_empty())
                        .map(|units| missing_units_text(address.letter_units.len(), &units)),
                    "dgeq": in_dgeq,
                    "id_provinc": address.id_provinc,
                    "code": code,
                    "deplacable": true,
                    "deplacee": address.moved,
                },
                "geometry": { "type": "Point", "coordinates": [address.lon, address.lat] },
            });
            set_other_units(&mut feature, address);
            feature
        };
        // Civic numbers of the expanded property registry ranges not combined, by unit, street and start
        // Expanded ranges (by unit, street and start) with the OSM address of one of their civic numbers within
        // `MAX_OSM_DISTANCE_M` of the point of the unit
        let mut ranges_on_osm_point: HashSet<(&String, &String, i32)> = HashSet::new();
        // Units with addresses on several streets, one of them having its OSM address within this distance
        let mut units_on_osm_point: HashSet<&str> = HashSet::new();
        for (address, keyed) in addresses.iter().zip(&pr) {
            let range = address.expanded_range();
            if range.is_none() && !address.on_several_streets {
                continue;
            }
            let point = (address.lon, address.lat);
            let is_on_osm_address = keyed
                .keys
                .iter()
                .filter_map(|key| osm_match(osm.by_key.get(&(key.clone(), address.civic)), point))
                .any(|found| found.closest().1 <= MAX_OSM_DISTANCE_M);
            if !is_on_osm_address {
                continue;
            }
            if let Some(range) = range {
                ranges_on_osm_point.insert((
                    &address.id_provinc,
                    &address.street_name,
                    range.start,
                ));
            }
            if address.on_several_streets {
                units_on_osm_point.extend(address.unit_ids());
            }
        }
        // (Street key, civic number, civic suffix) of the property registry addresses with a civic suffix: their
        // RQA address is combined with them, not with the address without civic suffix at their civic number
        let pr_suffixes: HashSet<(&str, i32, &str)> = addresses
            .iter()
            .zip(&pr)
            .filter(|(address, _)| address.is_pr_suffix_address())
            .flat_map(|(address, keyed)| {
                let suffix = address.distinct_suffix().unwrap_or_default();
                keyed
                    .keys
                    .iter()
                    .map(move |key| (key.as_str(), address.civic, suffix))
            })
            .collect();
        let mut ranges: Vec<RangeSummary> = Vec::new();
        let mut range_index: HashMap<(&String, &String, i32), usize> = HashMap::new();
        // A unit has one address row per dwelling: one point per unit, civic number and street
        let mut seen = HashSet::new();
        let street_keys: Vec<Vec<String>> = pr
            .iter()
            .zip(&name_keys)
            .map(|(keyed, name_keys)| rqa_street_keys(keyed, name_keys))
            .collect();
        // Units (`id_provinc`) of the property registry addresses with units in their civic letters, by street key
        // and civic number: the RQA units of a civic number are theirs, not those of the address without unit of
        // another unit with this civic number (139-1 à 139-5, a building, and 139, a house)
        let mut units_with_letter_units: HashMap<(&String, i32), HashSet<&String>> = HashMap::new();
        for (address, keyed) in addresses.iter().zip(&pr) {
            if !address.letter_units.is_empty() {
                for key in &keyed.keys {
                    units_with_letter_units
                        .entry((key, address.civic))
                        .or_default()
                        .insert(&address.id_provinc);
                }
            }
        }
        // Units of the property registry addresses at each street key and civic number, and the address of the
        // building with the most apartment numbers, the first one by `id_provinc` among equals: when a civic number
        // has several buildings, the RQA units which are not in the property registry are in this one
        let mut pr_units: HashMap<(&String, i32), HashSet<&String>> = HashMap::new();
        let mut largest_buildings: HashMap<(&String, i32), (Reverse<usize>, &String)> =
            HashMap::new();
        // Property registry addresses with apartment numbers at each street key and civic number: several when the
        // units have distinct doors or are in distinct buildings (see `merge_building_units`)
        let mut with_apartments: HashMap<(&String, i32), Vec<&PrAddress>> = HashMap::new();
        for (address, keyed) in addresses.iter().zip(&pr) {
            let units = &address.letter_units;
            for key in &keyed.keys {
                let at = (key, address.civic);
                pr_units.entry(at).or_default().extend(units);
                if address.apartment.is_some() {
                    with_apartments.entry(at).or_default().push(address);
                    let building = (Reverse(units.len()), &address.id_provinc);
                    let largest = largest_buildings.entry(at).or_insert(building);
                    *largest = building.min(*largest);
                }
            }
        }
        // (Street key, civic number) of the property registry addresses without unit in their civic letters nor
        // civic suffix: the RQA address without unit at their civic number is theirs
        let pr_without_letter_units: HashSet<(&String, i32)> = addresses
            .iter()
            .zip(&pr)
            .filter(|(address, _)| {
                address.letter_units.is_empty() && !address.is_pr_suffix_address()
            })
            .flat_map(|(address, keyed)| keyed.keys.iter().map(|key| (key, address.civic)))
            .collect();
        // Addresses of the units with the same address as another unit, which has the matricule of its RQA addresses
        // (see `UnitLinks::same_address_unit`): with their street keys, this other unit and their RQA street name
        let mut same_address_as: Vec<(&PrAddress, &Vec<String>, &str, Option<&String>)> =
            Vec::new();
        'addresses: for ((address, keyed), street_keys) in
            addresses.iter().zip(&pr).zip(&street_keys)
        {
            // Civic suffix of a RQA address accepted without property registry address, or of a property registry
            // address with a civic suffix: a distinct address
            let suffix = address.distinct_suffix();
            if !address.in_bounds
                || !seen.insert((
                    &address.id_provinc,
                    address.civic,
                    suffix,
                    &address.street_name,
                ))
            {
                continue;
            }
            // Combined with the RQA addresses of its own unit only; a civic number of an expanded range is the one
            // of its unit alone (see `PrAddress::other_unit_civics`)
            // Without unit in its civic letters while another unit has some at its civic number, the RQA address
            // without unit is its own, whatever its matricule: a house (1300) and the chalets of its lot (1300-1 à
            // 1300-5), whose matricule the RQA gives to every address of the civic number
            let has_rqa_address_without_unit = |key: &str| {
                let at = (key.to_string(), address.civic);
                address.letter_units.is_empty()
                    && suffix.is_none()
                    && rqa_without_unit.contains(&at)
                    && units_with_letter_units
                        .get(&(&at.0, at.1))
                        .is_some_and(|units| units.iter().any(|unit| **unit != address.id_provinc))
            };
            // Kept by hand (see `AddressAction::Keep`): an address the RQA lacks, whatever OSM has on its point
            let kept = decisions
                .get(&(
                    address.id_provinc.clone(),
                    address.civic,
                    address.street_name.clone(),
                ))
                .is_some_and(|d| d.action == Some(AddressAction::Keep));
            // The other addresses with apartment numbers at its civic number, when it has some too
            let other_doors = |key: &str| -> Vec<&PrAddress> {
                with_apartments
                    .get(&(&key.to_string(), address.civic))
                    .filter(|_| address.apartment.is_some())
                    .into_iter()
                    .flatten()
                    .filter(|other| other.id_provinc != address.id_provinc)
                    .copied()
                    .collect()
            };
            let pr_unit = |key: &str| {
                let point = (address.lon, address.lat);
                let on_point = osm
                    .by_key
                    .get(&(key.to_string(), address.civic))
                    .into_iter()
                    .flatten()
                    .any(|osm| with_distance(osm, point).1 <= MAX_OSM_DISTANCE_M);
                PrUnit {
                    ids: address.unit_ids().collect(),
                    point,
                    in_osm: on_point && !kept,
                    is_distinct_door: address.is_door && !other_doors(key).is_empty(),
                }
            };
            let of_other_units = |key: &str| {
                address.rqa_id.is_none()
                    && address.expanded_range().is_none()
                    && !has_rqa_address_without_unit(key)
                    && unit_links.of_other_units(key, address.civic, &pr_unit(key))
            };
            let (key, in_dgeq) =
                match match_address(keyed, &pr_index, &rqa, &rqa_to_validate, &dgeq, &base_keys)
                    .and_then(|(key, in_dgeq)| {
                        // A property registry address with a civic suffix is combined with the RQA address with
                        // this suffix at its civic number
                        let without_rqa_suffix = address.is_pr_suffix_address()
                            && suffix.is_some_and(|suffix| {
                                rqa_suffix(&rqa_suffixes, &key, address.civic, suffix).is_none()
                            });
                        if of_other_units(&key) {
                            Err(Unmatched::RqaOfOtherUnit)
                        } else if without_rqa_suffix {
                            Err(Unmatched::NotInRqa)
                        } else {
                            Ok((key, in_dgeq))
                        }
                    }) {
                    Ok(matched) => matched,
                    Err(reason) => 'unmatched: {
                        // Accepted by hand with its civic suffix: combined whatever the other RQA addresses at
                        // its civic number
                        if suffix.is_some() && address.rqa_id.is_some() {
                            break 'unmatched (keyed.keys[0].clone(), false);
                        }
                        let Some(range) = address.expanded_range() else {
                            // Missing in the RQA and kept by hand (see `AddressAction::Keep`): combined on the RQA
                            // street of the other civic numbers, and reported to the RQA
                            if kept
                                && matches!(reason, Unmatched::NotInRqa | Unmatched::RqaOfOtherUnit)
                            {
                                let key = keyed
                                    .keys
                                    .iter()
                                    .find(|key| names_by_key.contains_key(*key))
                                    .unwrap_or(&keyed.keys[0]);
                                let base = base_keys.get(key).unwrap_or(key);
                                break 'unmatched (
                                    key.clone(),
                                    only_simple(&dgeq, base, address.civic),
                                );
                            }
                            let mut feature = unmatched_feature(address, street_keys, reason);
                            // A range too long, or with an apartment number or a civic letter which is neither a
                            // unit number nor a civic suffix of one letter, is not expanded
                            feature["properties"]["avertissement_plage"] = json!(address
                                .range
                                .map(|range| if range.plain || range.lettered {
                                    "trop_longue"
                                } else {
                                    "suffixe_unite"
                                }));
                            features.push(feature);
                            continue 'addresses;
                        };
                        let index = *range_index
                            .entry((&address.id_provinc, &address.street_name, range.start))
                            .or_insert_with(|| {
                                ranges.push(RangeSummary::new(address, range, street_keys));
                                ranges.len() - 1
                            });
                        // Whether the DGEQ has the civic number, only simple
                        let in_dgeq = keyed
                            .keys
                            .iter()
                            .filter_map(|key| {
                                let base = base_keys.get(key).unwrap_or(key);
                                dgeq.get(&(base.clone(), address.civic)).copied()
                            })
                            .max();
                        let in_osm = keyed
                            .keys
                            .iter()
                            .any(|key| osm.by_key.contains_key(&(key.clone(), address.civic)));
                        if !ranges[index].add(address.civic, reason, in_dgeq, in_osm, kept) {
                            continue 'addresses;
                        }
                        // Kept by hand: combined on the RQA street of the other civic numbers
                        let key = keyed
                            .keys
                            .iter()
                            .find(|key| names_by_key.contains_key(*key))
                            .unwrap_or(&keyed.keys[0])
                            .clone();
                        (key, in_dgeq == Some(true))
                    }
                };
            // With a civic suffix, its DGEQ address is the one with its suffix
            let in_dgeq = match suffix {
                Some(suffix) => {
                    let base = base_keys.get(&key).unwrap_or(&key);
                    dgeq_suffixes
                        .get(&(base.clone(), address.civic))
                        .is_some_and(|letters| letters.iter().any(|letter| letter == suffix))
                }
                None => in_dgeq,
            };
            // One of the property registry and RQA points closest to the street of the address, the other one
            // closer to another street: on the wrong lot
            let base = base_keys.get(&key).unwrap_or(&key);
            let on_street = |point: (f64, f64)| {
                closest_streets
                    .get(&point_key(point))
                    .map(|street| street == base)
            };
            // A unit whose point is on its entrance, or moved by hand on its door, is on its lot, even closer to
            // another street (e.g. a house at the end of a lane, behind the lots of the next street)
            let on_door = address.entrance_aligned || address.moved;
            // Not a RQA address accepted without property registry address: it has no point of a unit, its point
            // being its RQA point or the one moved by hand on its door
            let wrong_lot = rqa_points
                .get(&(key.clone(), address.civic))
                .filter(|&&(lon, lat)| {
                    address.rqa_id.is_none()
                        && distance_meters(address.lat, address.lon, lat, lon)
                            > MIN_WRONG_LOT_DISTANCE_M
                })
                .and_then(|&rqa_point| {
                    match (on_street((address.lon, address.lat)), on_street(rqa_point)) {
                        (Some(false), Some(true)) if !on_door => Some(WrongLot::Pr),
                        (Some(true), Some(false)) => Some(WrongLot::Rqa),
                        _ => None,
                    }
                });
            // The RQA point accepted by hand: the point of the unit is to correct in the property registry
            let rqa_accepted = decisions
                .get(&(
                    address.id_provinc.clone(),
                    address.civic,
                    address.street_name.clone(),
                ))
                .is_some_and(|d| d.action == Some(AddressAction::AcceptRqa));
            if wrong_lot == Some(WrongLot::Pr) && !rqa_accepted {
                let mut feature =
                    unmatched_feature(address, street_keys, Unmatched::PrOnOtherStreet);
                feature["properties"]["rqa_comparee"] =
                    json!(rqa_point_ids.get(&(key.clone(), address.civic)));
                features.push(feature);
                continue;
            }
            let suggested_street = (address.rqa_id.is_none()
                && far_rqa_point(&rqa_points, &key, address.civic, (address.lon, address.lat)))
            .then(|| neighbours.get(&point_key((address.lon, address.lat))))
            .flatten()
            .and_then(|neighbours| out_of_sequence(&key, address.civic, neighbours, &names_by_key));
            // Accepted by hand: right after all, combined
            let accepted_out_of_sequence = decisions
                .get(&(
                    address.id_provinc.clone(),
                    address.civic,
                    address.street_name.clone(),
                ))
                .is_some_and(|d| d.action == Some(AddressAction::AcceptOutOfSequence));
            if let Some(suggested_street) = suggested_street.filter(|_| !accepted_out_of_sequence) {
                let mut feature =
                    unmatched_feature(address, street_keys, Unmatched::CivicOutOfSequence);
                feature["properties"]["rue_suggeree"] = json!(suggested_street);
                features.push(feature);
                continue;
            }
            // Ignored by hand, its sources unchanged since: not combined, whatever its sources
            if ignored
                .find(&address.street_name, street_keys, address.civic)
                .is_some_and(|ignored| !ignored.to_revalidate())
            {
                features.push(unmatched_feature(address, street_keys, Unmatched::Ignored));
                continue;
            }
            // The address is combined
            let rqa_name = names_by_key.get(&key);
            // In the building of the unit of the matricule of its RQA address, or with the address in OSM on its
            // point: the same combined address, on the point of that unit
            let same_address_unit = (address.rqa_id.is_none()
                && address.expanded_range().is_none()
                && !has_rqa_address_without_unit(&key))
            .then(|| unit_links.same_address_unit(&key, address.civic, &pr_unit(&key)))
            .flatten();
            if let Some(other_unit) = same_address_unit {
                same_address_as.push((address, street_keys, other_unit, rqa_name.copied()));
                continue;
            }
            // Without unit in its civic letters, while another unit has some at its civic number: the RQA units
            // are those of the other unit
            let units_of_other_unit = address.letter_units.is_empty()
                && units_with_letter_units
                    .get(&(&key, address.civic))
                    .is_some_and(|units| units.iter().any(|unit| **unit != address.id_provinc));
            // The units of a civic number are those of its address without civic suffix
            let horizontal = horizontal_units
                .get(&(key.clone(), address.civic))
                .filter(|_| suffix.is_none() && !units_of_other_unit);
            let own_units = match suffix {
                Some(suffix) => {
                    rqa_suffix(&rqa_suffixes, &key, address.civic, suffix).map(|rqa| &rqa.units)
                }
                None if units_of_other_unit => None,
                None => rqa_units.get(&(key.clone(), address.civic)),
            };
            // With a civic suffix, its OSM address is the one with its suffix in the housenumber
            let found = match suffix {
                Some(suffix) => {
                    osm.by_suffix
                        .get(&(key.clone(), address.civic, suffix.to_string()))
                }
                None => osm.by_key.get(&(key.clone(), address.civic)),
            };
            let found_at_civic = found;
            // Its own OSM address has no unit either: those with a unit are the ones of the other unit. With other
            // doors at its civic number, each OSM address is the one of a single door
            let other_doors = other_doors(&key);
            let own_found: Option<Vec<osm::OsmAddress>> = match found {
                Some(found) if units_of_other_unit => {
                    let without_unit = found.iter().filter(|osm| osm.unit.is_none());
                    Some(without_unit.cloned().collect())
                }
                Some(found) if !other_doors.is_empty() => {
                    Some(own_osm_addresses(found, address, &other_doors))
                }
                _ => None,
            };
            let found = match &own_found {
                Some(own_found) => Some(own_found).filter(|found| !found.is_empty()),
                None => found,
            };
            // Units of the property registry address missing in the RQA, to report; those in OSM are combined,
            // OSM being the source of truth
            let missing = missing_units(
                &address.letter_units,
                all_units(&rqa_units, &horizontal_units, &(key.clone(), address.civic)).as_ref(),
            );
            let osm_units = missing.iter().filter(|unit| {
                found.is_some_and(|found| found.iter().any(|osm| osm.unit.as_ref() == Some(*unit)))
            });
            // Another unit also has units in its civic letters at its civic number (329-1 and 329-2, two houses on
            // their own lots): each one has its own units among the RQA units of the civic number
            let shares_rqa_units = units_with_letter_units
                .get(&(&key, address.civic))
                .is_some_and(|units| units.iter().any(|unit| **unit != address.id_provinc));
            let is_largest_building = largest_buildings
                .get(&(&key, address.civic))
                .is_some_and(|(_, id_provinc)| **id_provinc == address.id_provinc);
            let is_own_unit = |unit: &String| {
                !shares_rqa_units
                    || address.letter_units.contains(unit)
                    || is_largest_building
                        && !pr_units
                            .get(&(&key, address.civic))
                            .is_some_and(|units| units.contains(unit))
            };
            // The unit of a door is on it, not on its own RQA point
            let is_behind_door =
                |unit: &String| address.is_door && address.letter_units.contains(unit);
            let horizontal_behind_door = horizontal
                .into_iter()
                .flatten()
                .map(|(unit, ..)| unit)
                .filter(|unit| is_behind_door(unit));
            let mut units: Vec<String> = own_units
                .into_iter()
                .flatten()
                .filter(|unit| is_own_unit(unit))
                .chain(horizontal_behind_door)
                .chain(osm_units)
                .cloned()
                .collect();
            sort_units(&mut units);
            let units = (!units.is_empty()).then_some(units);
            let units = units.as_ref();
            // With units, the address without unit is an address too when the RQA has it, unless it is the one of
            // another unit of the property registry (a house, besides the building with the units), or of the
            // building or door with the most apartment numbers
            let without_unit = units.is_some()
                && suffix.is_none()
                && rqa_plain.contains(&(key.clone(), address.civic))
                && (address.apartment.is_none() || is_largest_building)
                && (address.letter_units.is_empty()
                    || !pr_without_letter_units.contains(&(&key, address.civic)));
            // The DGEQ has the units of a building as distinct addresses
            let in_dgeq = in_dgeq
                || (units.is_some() || horizontal.is_some()) && {
                    let base = base_keys.get(&key).unwrap_or(&key);
                    dgeq.contains_key(&(base.clone(), address.civic))
                };
            let distance = rqa_points
                .get(&(key.clone(), address.civic))
                .and_then(|&(lon, lat)| {
                    distance_m(Some(address.lat), Some(address.lon), Some(lat), Some(lon))
                });
            // The streets are validated before the addresses: the OSM street of an incomplete combined
            // street may lack its discriminator in its `official_name`
            let street_complete = rqa_name.is_some_and(|name| complete.contains(*name));
            let point = (address.lon, address.lat);
            let decision = decisions.get(&(
                address.id_provinc.clone(),
                address.civic,
                address.street_name.clone(),
            ));
            // The OSM address accepted by hand (its property registry point is to correct), while it still has
            // the address, even when it is closer to another door of its civic number
            let accepted = decision
                .and_then(|d| d.accepted_osm_id.as_ref())
                .and_then(|id| {
                    let found = if other_doors.is_empty() {
                        found
                    } else {
                        found_at_civic
                    };
                    found?.iter().find(|osm| &osm.osm_id == id)
                })
                .map(|osm| with_distance(osm, point));
            // A civic number of an expanded range with one of its civic numbers on the point, or an address of a
            // unit on several streets with one of its addresses on the point: the property registry has a single
            // point for them, the others being split on their own points in OSM
            let unit_on_point = address.expanded_range().is_some_and(|range| {
                ranges_on_osm_point.contains(&(
                    &address.id_provinc,
                    &address.street_name,
                    range.start,
                ))
            }) || (address.on_several_streets
                && address.unit_ids().any(|id| units_on_osm_point.contains(id)));
            let is_confirmed = |suffix: Option<&str>| {
                with_confirmed_osm_place.contains(&(
                    key.clone(),
                    address.civic,
                    suffix.map(String::from),
                ))
            };
            let place_confirmed =
                decision.is_some_and(|d| d.osm_place_confirmed) || is_confirmed(suffix);
            // On the point within `MAX_OSM_DISTANCE_M`, or accepted by hand. A RQA address accepted without property
            // registry address on its RQA point, not moved by hand on its door, is on its OSM point within
            // `MAX_UNMOVED_OSM_DISTANCE_M`: the RQA points are not on the doors
            let on_rqa_point = address.rqa_id.is_some() && !address.moved;
            // So is a property registry address with a civic suffix: the point of its unit is not on the door of
            // each of its civic suffixes
            let tolerance = if on_rqa_point || address.is_pr_suffix_address() {
                MAX_UNMOVED_OSM_DISTANCE_M
            } else {
                MAX_OSM_DISTANCE_M
            };
            let base = base_keys.get(&key).unwrap_or(&key);
            let codes = postal_codes
                .get(&(key.clone(), address.civic))
                .map(Vec::as_slice)
                .unwrap_or_default();
            let address_postal_names = address_postal_names(codes, &postal_names);
            // Its postal code still gives its city
            let has_no_postal_code = without_postal_code.contains(&(key.clone(), address.civic));
            let codes = if has_no_postal_code { &[] } else { codes };
            let cities = accepted_cities(&municipality_name, &address_postal_names);
            let street = rqa_name.and_then(|name| corrected.get(*name));
            let former_municipality = former_municipalities.get(&point_key(point));
            let borough = boroughs.get(&point_key(point));
            // In a former municipality, its `addr:suburb`, or a borough, its `addr:borough`: the discriminator of
            // its street and its Canada Post name, often former municipalities, are not its `addr:city`
            let is_in_part = former_municipality.is_some() || borough.is_some();
            let osm_cities = if is_in_part {
                cities.clone()
            } else {
                osm_cities(
                    street.map(String::as_str),
                    &municipality_name,
                    &address_postal_names,
                )
            };
            // Its Canada Post names, when the discriminator of its street is not one of them: `addr:city` to choose
            // by hand
            let city_to_choose = (!is_in_part
                && is_city_to_choose(street.map(String::as_str), &address_postal_names))
            .then_some(&address_postal_names);
            let osm_status = compare_with_osm(&OsmComparison {
                point,
                street_complete,
                found,
                accepted,
                on_any_section: osm
                    .by_base_key
                    .get(&(base.clone(), address.civic))
                    .filter(|_| suffix.is_none() && other_doors.is_empty()),
                same_address: match suffix {
                    None if other_doors.is_empty() => {
                        osm.by_spaced_key.get(&(spaced_key(&key), address.civic))
                    }
                    _ => found,
                },
                tolerance,
                unit_on_point,
                place_confirmed,
                on_rqa_point,
                forced_osm: decision.and_then(|d| d.forced_osm.as_ref()),
                postal_codes: codes,
                has_no_postal_code,
                cities: &osm_cities,
                suburb: former_municipality.map(String::as_str),
                borough: borough.map(String::as_str),
            });
            if osm_status.status == OsmStatus::Absent {
                not_in_osm.push((features.len(), point));
            }
            let in_osm = osm_status.address;
            let on_osm_point = osm_status.on_point();
            // The decision on a RQA address accepted without property registry address is on its RQA address
            let rqa_decision = address
                .rqa_id
                .as_deref()
                .and_then(|id| accepted_by_id.get(id));
            let mut feature = json!({
                "type": "Feature",
                "properties": {
                    "combinee": true,
                    "code": code,
                    "numero": address.civic,
                    "etiquette": format!("{}{}", address.civic, suffix.unwrap_or_default()),
                    "odonyme": rqa_name,
                    "rue": street,
                    "unites": units.map(|units| units.join(", ")),
                    "unites_manquantes_rqa": (!missing.is_empty())
                        .then(|| missing_units_text(address.letter_units.len(), &missing)),
                    "signalee": decision.is_some_and(|d| d.report)
                        || rqa_decision.is_some_and(|rqa| rqa.report),
                    "signalee_mamh": decision.is_some_and(|d| d.report_mamh)
                        || rqa_decision.is_some_and(|rqa| rqa.report_mamh),
                    "distance_rqa_m": distance.filter(|_| address.rqa_id.is_none()),
                    "id_provinc": address.rqa_id.is_none().then_some(&address.id_provinc),
                    "identifiant_unique_adresse": address.rqa_id,
                    "dgeq": in_dgeq,
                    "logements": address.has_flats,
                    "code_postal": (!codes.is_empty()).then(|| codes.join(", ")),
                    "code_postal_inexistant": has_no_postal_code,
                    "ville": osm_cities.first(),
                    "villes": cities,
                    "odonyme_pr": address.street_name,
                    "decision": decision.and_then(|d| d.action),
                    "raison_decision": decision
                        .and_then(|d| d.reason.as_ref())
                        .or(rqa_decision.and_then(|rqa| rqa.reason.as_ref())),
                    "osm_accepte": decision.and_then(|d| d.accepted_osm_id.as_ref()),
                    "rqa_accepte": decision.and_then(|d| d.accepted_rqa_id.as_ref()),
                    "rqa_autre_terrain": wrong_lot == Some(WrongLot::Rqa),
                    // Not a civic number of a range, nor an address with a civic suffix or of a unit on several
                    // streets, on its OSM address: the point moved would be the one of the unit, of every civic
                    // number, civic suffix or street of the unit
                    // Nor the address of several units of a building, which stays on its OSM address
                    "deplacable": address.rqa_id.is_some()
                        || !is_on_osm_point(address, place_confirmed)
                        || on_osm_point.is_none(),
                    "deplacee": address.moved,
                    "osm_lon": in_osm.filter(|_| address.rqa_id.is_some()).map(|(osm, _)| osm.lon),
                    "osm_lat": in_osm.filter(|_| address.rqa_id.is_some()).map(|(osm, _)| osm.lat),
                },
                "geometry": { "type": "Point", "coordinates": point_of(address, on_osm_point, place_confirmed) },
            });
            // Apart: the `json!` macro has a limit of keys
            feature["properties"]["raison_signalement"] = json!(decision
                .and_then(|d| d.report_reason.as_ref())
                .or(rqa_decision.and_then(|rqa| rqa.report_reason.as_ref())));
            feature["properties"]["raison_signalement_mamh"] = json!(decision
                .and_then(|d| d.report_mamh_reason.as_ref())
                .or(rqa_decision.and_then(|rqa| rqa.report_mamh_reason.as_ref())));
            feature["properties"]["raison_osm_accepte"] =
                json!(decision.and_then(|d| d.accepted_osm_reason.as_ref()));
            feature["properties"]["raison_osm_force"] =
                json!(decision.and_then(|d| d.forced_osm_reason.as_ref()));
            set_other_units(&mut feature, address);
            let is_shown_in_osm =
                is_on_osm_point(address, place_confirmed) && on_osm_point.is_some();
            feature["properties"]["a_placer"] = json!(address.to_place && !is_shown_in_osm);
            set_approximation(&mut feature, address, !is_shown_in_osm);
            feature["properties"]["portes_distinctes"] = json!(!other_doors.is_empty());
            feature["properties"]["plusieurs_rues"] = json!(address.on_several_streets);
            feature["properties"]["point_hors_role"] = json!(address.rqa_id.is_some());
            // The doors of a civic number are told apart by their unit
            if let ([unit], false) = (address.letter_units.as_slice(), other_doors.is_empty()) {
                feature["properties"]["etiquette"] = json!(format!("{unit}-{}", address.civic));
            }
            feature["properties"]["suffixe"] = json!(suffix);
            feature["properties"]["ville_a_choisir"] = json!(city_to_choose);
            feature["properties"]["ancienne_municipalite"] = json!(former_municipality);
            feature["properties"]["arrondissement"] = json!(borough);
            feature["properties"]["sans_unite"] = json!(without_unit);
            osm_status.set_properties(&mut feature);
            features.push(feature);
            // A unit with its own point is a combined address on its RQA point
            for (unit, lon, lat) in horizontal
                .into_iter()
                .flatten()
                .filter(|(unit, ..)| is_own_unit(unit) && !is_behind_door(unit))
            {
                let mut feature = json!({
                    "type": "Feature",
                    "properties": {
                        "combinee": true,
                        "code": code,
                        "numero": address.civic,
                        "etiquette": format!("{unit}-{}", address.civic),
                        "odonyme": rqa_name,
                        "rue": rqa_name.and_then(|name| corrected.get(*name)),
                        "unites": unit,
                        "id_provinc": address.id_provinc,
                        "dgeq": in_dgeq,
                        "logements": address.has_flats,
                    },
                    "geometry": { "type": "Point", "coordinates": [lon, lat] },
                });
                set_other_units(&mut feature, address);
                features.push(feature);
            }
            // A civic suffix is a distinct combined address (see `separate_suffixes`): on the point of the unit
            // when its RQA point is the one of its civic number, else on its own RQA point, or on its point moved by
            // hand on its door (see `move_rqa_address`). Its OSM address is the one with its suffix in the
            // housenumber (see `OsmIndex::by_suffix`), within `MAX_OSM_DISTANCE_M`, or within
            // `MAX_UNMOVED_OSM_DISTANCE_M` of its own RQA point, not on its door; the address is then on the map at
            // its OSM point, as a RQA address without property registry address (see `point_of`).
            for RqaSuffix {
                suffix,
                units,
                id,
                own_point,
                moved,
                forced_osm,
                forced_osm_reason,
            } in rqa_suffixes
                .get(&(key.clone(), address.civic))
                .filter(|_| suffix.is_none())
                .into_iter()
                .flatten()
                .filter(|rqa| {
                    !pr_suffixes.contains(&(key.as_str(), address.civic, rqa.suffix.as_str()))
                })
            {
                let point = moved.or(*own_point).unwrap_or(point);
                let former_municipality = former_municipalities.get(&point_key(point));
                let borough = boroughs.get(&point_key(point));
                let on_rqa_point = own_point.is_some() && moved.is_none();
                let tolerance = if on_rqa_point {
                    MAX_UNMOVED_OSM_DISTANCE_M
                } else {
                    MAX_OSM_DISTANCE_M
                };
                let in_dgeq = dgeq_suffixes
                    .get(&(base.clone(), address.civic))
                    .is_some_and(|letters| letters.contains(suffix));
                let found = osm
                    .by_suffix
                    .get(&(key.clone(), address.civic, suffix.clone()));
                let osm_status = compare_with_osm(&OsmComparison {
                    point,
                    street_complete,
                    found,
                    accepted: None,
                    on_any_section: None,
                    same_address: found,
                    tolerance,
                    unit_on_point: false,
                    place_confirmed: is_confirmed(Some(suffix.as_str())),
                    on_rqa_point,
                    forced_osm: forced_osm.as_ref(),
                    postal_codes: codes,
                    has_no_postal_code,
                    cities: &osm_cities,
                    suburb: former_municipality.map(String::as_str),
                    borough: borough.map(String::as_str),
                });
                if osm_status.status == OsmStatus::Absent {
                    not_in_osm.push((features.len(), point));
                }
                let in_osm = osm_status.address;
                // An address on its own RQA point or moved by hand is on the map at its OSM point, when on it
                let (suffix_point, to_place) = match osm_status.on_point() {
                    Some((osm, _)) if own_point.is_some() || moved.is_some() => {
                        ([osm.lon, osm.lat], false)
                    }
                    _ => {
                        // Not moved by hand: on its own RQA point, or on the point of the unit
                        let to_place = moved.is_none() && (own_point.is_some() || address.to_place);
                        ([point.0, point.1], to_place)
                    }
                };
                let mut feature = json!({
                    "type": "Feature",
                    "properties": {
                        "combinee": true,
                        "code": code,
                        "numero": address.civic,
                        "suffixe": suffix,
                        "etiquette": format!("{}{suffix}", address.civic),
                        "odonyme": rqa_name,
                        "rue": street,
                        "id_provinc": address.id_provinc,
                        "dgeq": in_dgeq,
                        "logements": address.has_flats,
                        "code_postal": (!codes.is_empty()).then(|| codes.join(", ")),
                        "code_postal_inexistant": has_no_postal_code,
                        "ville": osm_cities.first(),
                        "villes": cities,
                        "identifiant_unique_adresse": id,
                        "raison_osm_force": forced_osm_reason,
                        // Moved by hand, it has its own point, apart from the one of the unit
                        "deplacable": true,
                        "a_placer": to_place,
                        "deplacee": moved.is_some(),
                        "osm_lon": in_osm.map(|(osm, _)| osm.lon),
                        "osm_lat": in_osm.map(|(osm, _)| osm.lat),
                    },
                    "geometry": { "type": "Point", "coordinates": suffix_point },
                });
                // Apart: the `json!` macro has a limit of keys
                feature["properties"]["unites"] =
                    json!((!units.is_empty()).then(|| units.join(", ")));
                feature["properties"]["ville_a_choisir"] = json!(city_to_choose);
                // Only on the point of the unit, not on its own point
                feature["properties"]["plusieurs_rues"] =
                    json!(address.on_several_streets && own_point.is_none() && moved.is_none());
                feature["properties"]["point_hors_role"] =
                    json!(address.rqa_id.is_some() || own_point.is_some() || moved.is_some());
                feature["properties"]["ancienne_municipalite"] = json!(former_municipality);
                feature["properties"]["arrondissement"] = json!(borough);
                let is_on_unit_point = own_point.is_none() && moved.is_none();
                set_approximation(&mut feature, address, is_on_unit_point);
                set_other_units(&mut feature, address);
                osm_status.set_properties(&mut feature);
                features.push(feature);
            }
        }
        features.extend(rqa_without_pr(
            code, rqa_view, &addresses, &pr, &name_keys, &osm, &ignored,
        ));
        for summary in ranges {
            features.extend(summary.feature(&unmatched_feature));
        }
        // A unit with the same address as another unit is on the combined address of that unit, when it is combined
        for (address, street_keys, other_unit, rqa_name) in same_address_as {
            let combined = features.iter_mut().find(|feature| {
                let properties = &feature["properties"];
                properties["combinee"] == true
                    && properties["id_provinc"] == other_unit
                    && properties["numero"] == address.civic
                    && properties["suffixe"].is_null()
                    && properties["odonyme"].as_str() == rqa_name.map(String::as_str)
            });
            match combined {
                Some(feature) => {
                    let others = &mut feature["properties"]["id_provinc_meme_adresse"];
                    match others.as_array_mut() {
                        Some(others) => others.push(json!(address.id_provinc)),
                        None => *others = json!([address.id_provinc]),
                    }
                }
                // The other unit is out of the bounds, with its combined address
                None if !addresses
                    .iter()
                    .any(|address| address.in_bounds && address.id_provinc == other_unit) => {}
                None => features.push(unmatched_feature(
                    address,
                    street_keys,
                    Unmatched::RqaOfOtherUnit,
                )),
            }
        }
        // Not in OSM: placed on an entrance of its building in the iD editor, or added as a node
        let points: Vec<(f64, f64)> = not_in_osm.iter().map(|(_, point)| *point).collect();
        for ((index, _), on_entrance) in not_in_osm
            .iter()
            .zip(in_buildings_with_entrance(&points).await?)
        {
            features[*index]["properties"]["ajout_osm"] =
                json!(if on_entrance { "porte" } else { "noeud" });
        }
    }
    set_rqa_candidates(&mut features).await?;
    set_osm_tags(&mut features);
    Ok(features)
}

/// Features of the current RQA addresses of the municipality in the bounds without property registry address with
/// their civic number on their street (on the keys of the property registry addresses, see `pr_keys`), nor property
/// registry unit with this civic number linked by their matricule, at their RQA point (see `Unmatched::NotInPr`):
/// with their RQA id (`identifiant_unique_adresse`), label (with suffix and unit), RQA street name and decision.
/// One on a vacant lot and not in OSM is ignored without a saved decision (`ignoree_auto`, see
/// `is_ignored_automatically`).
///
/// * `rqa_view` - Current RQA addresses of the municipality in the bounds, except those accepted without property
///   registry address (see `rqa_in_bounds`)
/// * `addresses` - Property registry addresses of the municipality with the civic numbers in the bounds, of the
///   units and of the RQA addresses (see `pr_addresses`)
/// * `pr` - Street keys of `addresses`
/// * `name_keys` - Keys of the street names of `addresses`
/// * `osm` - OSM addresses of the municipality with the civic numbers of `rqa_view`
/// * `ignored` - Addresses of the municipality ignored by hand
fn rqa_without_pr(
    code: i32,
    rqa_view: Vec<RqaInBounds>,
    addresses: &[PrAddress],
    pr: &[KeyedAddress],
    name_keys: &[Vec<String>],
    osm: &OsmIndex,
    ignored: &IgnoredAddresses,
) -> Vec<Value> {
    // Not those of an address with a civic suffix which makes a distinct address (see
    // `PrAddress::distinct_suffix`): the other RQA addresses at its civic number are distinct addresses
    let in_pr: HashSet<(&String, i32)> = pr
        .iter()
        .zip(name_keys)
        .zip(addresses)
        .filter(|(_, address)| address.distinct_suffix().is_none())
        .flat_map(|((keyed, names), _)| {
            keyed.keys.iter().chain(names).map(|key| (key, keyed.civic))
        })
        .collect();
    // The RQA address with the civic suffix of a property registry address is combined with it
    let pr_suffixes: HashSet<(&String, i32, &str)> = pr
        .iter()
        .zip(name_keys)
        .zip(addresses)
        .filter(|(_, address)| address.is_pr_suffix_address())
        .flat_map(|((keyed, names), address)| {
            let suffix = address.distinct_suffix().unwrap_or_default();
            keyed
                .keys
                .iter()
                .chain(names)
                .map(move |key| (key, keyed.civic, suffix))
        })
        .collect();
    let units: HashSet<(&str, i32)> = addresses
        .iter()
        .flat_map(|address| {
            address
                .unit_ids()
                .map(|id| (pr_matricule(id), address.civic))
        })
        .collect();
    // Parsing a street name is costly: one key per distinct name
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut features = Vec::new();
    for rqa in rqa_view {
        let key = keys
            .entry(rqa.name.clone())
            .or_insert_with_key(|name| street_key(name, code));
        let linked = rqa
            .matricule
            .as_deref()
            .is_some_and(|matricule| units.contains(&(matricule, rqa.civic)));
        let with_pr_suffix = rqa
            .letter_suffix
            .as_deref()
            .is_some_and(|suffix| pr_suffixes.contains(&(&*key, rqa.civic, suffix)));
        if linked || with_pr_suffix || in_pr.contains(&(&*key, rqa.civic)) {
            continue;
        }
        let ignored = ignored.find(&rqa.name, std::slice::from_ref(key), rqa.civic);
        // In OSM on any section of its street: the OSM `addr:street` has no discriminator
        let base = rqa.name.split(" (").next().unwrap_or(&rqa.name);
        let base_key = keys
            .entry(base.to_string())
            .or_insert_with_key(|name| street_key(name, code))
            .clone();
        let ignored_automatically = is_ignored_automatically(
            rqa.category.as_deref(),
            rqa.decision.is_some() || rqa.revalidate || ignored.is_some(),
            osm.by_base_key.contains_key(&(base_key, rqa.civic)),
        );
        features.push(json!({
            "type": "Feature",
            "properties": {
                "combinee": false,
                "raison": Unmatched::NotInPr,
                "numero": rqa.civic,
                "etiquette": rqa.label,
                "odonyme": rqa.name,
                "odonyme_rqa": rqa.name,
                "identifiant_unique_adresse": rqa.id,
                "id_provinc": null,
                "code": code,
                "decision": match ignored {
                    Some(ignored) if !ignored.to_revalidate() => json!(AddressAction::Ignore),
                    _ if ignored_automatically => json!(AddressAction::Ignore),
                    _ => json!(rqa.decision),
                },
                "ignoree_auto": ignored_automatically,
                "deplacable": true,
                "a_revalider": rqa.revalidate
                    || ignored.is_some_and(|ignored| ignored.to_revalidate()),
                "sources_modifiees": ignored
                    .filter(|ignored| ignored.to_revalidate())
                    .map(|ignored| &ignored.changed_sources),
                "signalee": rqa.report,
                "signalee_mamh": rqa.report_mamh,
                "raison_signalement": rqa.report_reason,
                "raison_signalement_mamh": rqa.report_mamh_reason,
                "raison_decision": ignored
                    .and_then(|ignored| ignored.reason.as_ref())
                    .or(rqa.reason.as_ref()),
            },
            "geometry": { "type": "Point", "coordinates": [rqa.lon, rqa.lat] },
        }));
    }
    features
}

/// Corrected (homogenized) name of the combined streets of the municipality by their RQA name (see
/// `section_name_sql`), and the RQA names of the complete ones (see `completeness`)
pub(in crate::db::combined) async fn combined_names(
    code: i32,
    rqa_names: &HashSet<String>,
) -> Result<(HashMap<String, String>, HashSet<String>)> {
    let names: Vec<&String> = rqa_names.iter().collect();
    let rows: Vec<(String, Option<String>, bool)> = sqlx::query_as(&format!(
        "SELECT {name}, corrected, is_complete FROM {} c \
         WHERE municipality_code = $1 AND {name} IN (SELECT unnest($2::text[]))",
        get_full_combined_streets_table(),
        name = section_name_sql("c", "rqa_name")
    ))
    .bind(code)
    .bind(&names)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let complete = rows
        .iter()
        .filter(|(_, _, complete)| *complete)
        .map(|(name, _, _)| name.clone())
        .collect();
    let corrected = rows
        .into_iter()
        .filter_map(|(name, corrected, _)| Some((name, corrected?)))
        .collect();
    Ok((corrected, complete))
}

/// DGEQ addresses of the municipality with the civic numbers
async fn dgeq_addresses(code: i32, civics: &[i32]) -> Result<(Vec<KeyedAddress>, Suffixes)> {
    // `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT dgeq_odonym_street_name AS name, civic_number AS civic, \
         civic_number_suffix AS suffix, unit_number IS NOT NULL OR unit_number_suffix IS NOT NULL AS unit \
         FROM {} WHERE municipality_code = $1 AND civic_number IN (SELECT unnest($2::int[])) \
         AND dgeq_odonym_street_name IS NOT NULL",
        get_full_dgeq_addresses_view()
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Parsing a street name is costly: one key per distinct name, not per address
    let mut keys: HashMap<String, String> = HashMap::new();
    for r in &rows {
        keys.entry(r.get("name"))
            .or_insert_with_key(|name| street_key(name, code));
    }
    let rows: Vec<(&String, i32, Option<String>, bool)> = rows
        .iter()
        .map(|r| {
            let key = &keys[&r.get::<String, _>("name")];
            (key, r.get("civic"), r.get("suffix"), r.get("unit"))
        })
        .collect();
    let suffixes = separate_suffixes(
        rows.iter()
            .map(|(key, civic, suffix, unit)| (key.as_str(), *civic, suffix.as_deref(), *unit)),
    );
    let addresses = rows
        .iter()
        .map(|(key, civic, suffix, unit)| KeyedAddress {
            keys: vec![(*key).clone()],
            civic: *civic,
            simple: (suffix.is_none() && !unit)
                || is_separate_suffix(&suffixes, key, *civic, suffix.as_deref(), *unit),
        })
        .collect();
    Ok((addresses, suffixes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(key: &str, civic: i32, simple: bool) -> KeyedAddress {
        KeyedAddress {
            keys: vec![key.to_string()],
            civic,
            simple,
        }
    }

    #[test]
    fn test_point_of() {
        let osm = osm::OsmAddress {
            osm_id: "node/1".to_string(),
            element_type: "node".to_string(),
            entrance: true,
            unit: None,
            street: String::new(),
            postcode: None,
            city: None,
            suburb: None,
            borough: None,
            lon: -61.9,
            lat: 47.4,
            version: String::new(),
            street_in_other_case: None,
        };
        let mut unit = pr::range_address(148, 152);
        unit.range = None;
        let mut range_civic = pr::range_address(148, 152);
        range_civic.simple = true;
        let mut on_several_streets = unit.clone();
        on_several_streets.on_several_streets = true;
        let rqa = PrAddress::from_rqa("rqa", 148, None, "Chemin du Test", (1.0, 2.0), None);
        // (case, address, whether its place is confirmed, expected with its OSM address on its point)
        let cases = [
            ("property registry unit", unit.clone(), false, [0.0, 0.0]),
            ("place confirmed by hand", unit, true, [-61.9, 47.4]),
            (
                "range not expanded",
                pr::range_address(148, 152),
                false,
                [0.0, 0.0],
            ),
            (
                "civic number of an expanded range",
                range_civic,
                false,
                [-61.9, 47.4],
            ),
            (
                "unit with addresses on several streets",
                on_several_streets,
                false,
                [-61.9, 47.4],
            ),
            (
                "RQA address without property registry address",
                rqa,
                false,
                [-61.9, 47.4],
            ),
        ];
        for (label, address, place_confirmed, expected) in cases {
            assert_eq!(
                point_of(&address, Some((&osm, 12.0)), place_confirmed),
                expected,
                "{label}"
            );
            assert_eq!(
                point_of(&address, None, place_confirmed),
                [address.lon, address.lat],
                "{label}, without OSM address on its point"
            );
        }
    }

    #[test]
    fn test_letter_suffix() {
        // (civic suffix, has a unit, expected)
        let cases = [
            (Some("B"), false, Some("B")),
            (Some("b"), false, Some("B")),
            (Some("B"), true, None),
            (Some("B6"), false, None),
            (Some("½"), false, None),
            (Some("1"), false, None),
            (Some(""), false, None),
            (None, false, None),
        ];
        for (suffix, has_unit, expected) in cases {
            assert_eq!(
                letter_suffix(suffix, has_unit),
                expected.map(String::from),
                "{suffix:?}, unit: {has_unit}"
            );
        }
    }

    #[test]
    fn test_separate_suffixes() {
        let key = "chemin du gros-cap";
        // (description, addresses of the source: civic number, civic suffix, has a unit; expected suffixes by
        // civic number)
        type Rows = Vec<(i32, Option<&'static str>, bool)>;
        type Expected = Vec<(i32, Vec<&'static str>)>;
        let cases: Vec<(&str, Rows, Expected)> = vec![
            (
                "letters with the civic number alone",
                vec![
                    (1062, Some("b"), false),
                    (1062, None, false),
                    (1062, Some("A"), false),
                ],
                vec![(1062, vec!["A", "B"])],
            ),
            (
                "letters without the civic number alone",
                vec![(1062, Some("A"), false), (1062, Some("B"), false)],
                vec![],
            ),
            (
                "letter of another civic number",
                vec![(1062, None, false), (1064, Some("A"), false)],
                vec![],
            ),
            (
                "letter with a unit",
                vec![(1062, None, false), (1062, Some("A"), true)],
                vec![],
            ),
            (
                "fraction and several characters",
                vec![
                    (38, None, false),
                    (38, Some("½"), false),
                    (38, Some("B6"), false),
                    (38, Some("1/2"), false),
                ],
                vec![],
            ),
            (
                "civic number alone with units",
                vec![(1062, None, true), (1062, Some("A"), false)],
                vec![(1062, vec!["A"])],
            ),
            ("no address", vec![], vec![]),
        ];
        for (description, rows, expected) in cases {
            let suffixes = separate_suffixes(
                rows.iter()
                    .map(|(civic, suffix, unit)| (key, *civic, *suffix, *unit)),
            );
            let expected: Suffixes = expected
                .into_iter()
                .map(|(civic, letters)| {
                    let letters = letters.into_iter().map(String::from).collect();
                    ((key.to_string(), civic), letters)
                })
                .collect();
            assert_eq!(suffixes, expected, "{description}");
        }
    }

    #[test]
    fn test_is_separate_suffix() {
        let key = "chemin du gros-cap";
        let suffixes = Suffixes::from([((key.to_string(), 1062), vec!["A".to_string()])]);
        // (description, street key, civic number, civic suffix, has a unit, expected)
        let cases = [
            ("separate suffix", key, 1062, Some("A"), false, true),
            ("lowercase", key, 1062, Some("a"), false, true),
            ("with a unit", key, 1062, Some("A"), true, false),
            ("other suffix", key, 1062, Some("B"), false, false),
            ("without suffix", key, 1062, None, false, false),
            ("other civic number", key, 1064, Some("A"), false, false),
            (
                "other street",
                "chemin de gros-cap",
                1062,
                Some("A"),
                false,
                false,
            ),
        ];
        for (description, key, civic, suffix, has_unit, expected) in cases {
            assert_eq!(
                is_separate_suffix(&suffixes, key, civic, suffix, has_unit),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_rqa_street_keys() {
        let (name, section) = ("chemin du gros-cap", "chemin du gros-cap (l'etang-du-nord)");
        let rqa: SimpleIndex = HashMap::from([((section.to_string(), 1062), false)]);
        // (description, keys the address is matched on, keys of its street name, key of its RQA street)
        let cases = [
            (
                "RQA street of its matricule, named otherwise",
                vec![name, section],
                vec![name],
                Some(section),
            ),
            (
                "street in sections without a link: no key, RQA street of its name",
                vec![],
                vec![name, section],
                Some(section),
            ),
            ("not in the RQA", vec![name], vec![name], None),
            (
                "on another section than the one of the RQA address: not its RQA street",
                vec!["chemin du gros-cap (fatima)"],
                vec![name, section, "chemin du gros-cap (fatima)"],
                None,
            ),
        ];
        for (description, keys, name_keys, expected) in cases {
            let keyed = KeyedAddress {
                keys: keys.into_iter().map(String::from).collect(),
                civic: 1062,
                simple: true,
            };
            let name_keys: Vec<String> = name_keys.into_iter().map(String::from).collect();
            let street_keys = rqa_street_keys(&keyed, &name_keys);
            assert_eq!(
                rqa_key(&street_keys, 1062, &rqa).map(String::as_str),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_match_address() {
        let base_keys =
            HashMap::from([("route 199 (fatima)".to_string(), "route 199".to_string())]);
        let pr = address("route 199 (fatima)", 371, true);
        use Unmatched::*;
        /// (name, all property registry addresses, RQA addresses, DGEQ addresses, expected match)
        type Case<'a> = (
            &'a str,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Vec<KeyedAddress>,
            Result<bool, Unmatched>,
        );
        let cases: Vec<Case> = vec![
            (
                "not in RQA",
                vec![pr.clone()],
                vec![],
                vec![],
                Err(NotInRqa),
            ),
            (
                "RQA only",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![],
                Ok(false),
            ),
            (
                "RQA and DGEQ without discriminator",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![address("route 199", 371, true)],
                Ok(true),
            ),
            (
                "RQA on another section",
                vec![pr.clone()],
                vec![address("route 199 (havre-aux-maisons)", 371, true)],
                vec![],
                Err(NotInRqa),
            ),
            (
                "RQA with a suffix too",
                vec![pr.clone()],
                vec![
                    address("route 199 (fatima)", 371, true),
                    address("route 199 (fatima)", 371, false),
                ],
                vec![],
                Err(NotSimple),
            ),
            (
                "property registry unit with a unit too",
                vec![pr.clone(), address("route 199 (fatima)", 371, false)],
                vec![address("route 199 (fatima)", 371, true)],
                vec![],
                Err(NotSimple),
            ),
            (
                "DGEQ with units",
                vec![pr.clone()],
                vec![address("route 199 (fatima)", 371, true)],
                vec![address("route 199", 371, false)],
                Ok(false),
            ),
        ];
        for (name, all_pr, rqa, dgeq, expected) in cases {
            let result = match_address(
                &pr,
                &simple_index(&all_pr),
                &simple_index(&rqa),
                &ToValidate::new(),
                &simple_index(&dgeq),
                &base_keys,
            );
            assert_eq!(result.map(|(_, in_dgeq)| in_dgeq), expected, "{name}");
        }
    }

    #[test]
    fn test_match_address_of_the_address_itself() {
        use Unmatched::*;
        let rqa = simple_index(&[address("rue a", 1, true)]);
        let invalid_suffix = ToValidate::from([("rue a".to_string(), 1)]);
        let none = ToValidate::new();
        let cases: Vec<(&str, KeyedAddress, &ToValidate, Result<bool, Unmatched>)> = vec![
            ("simple", address("rue a", 1, true), &none, Ok(false)),
            (
                "with a suffix",
                address("rue a", 1, false),
                &none,
                Err(NotSimple),
            ),
            (
                "RQA suffix to validate",
                address("rue a", 1, true),
                &invalid_suffix,
                Err(InvalidSuffix),
            ),
            (
                "RQA suffix to validate, with a suffix too",
                address("rue a", 1, false),
                &invalid_suffix,
                Err(NotSimple),
            ),
            (
                "doubtful, without key",
                KeyedAddress {
                    keys: vec![],
                    civic: 1,
                    simple: true,
                },
                &invalid_suffix,
                Err(Doubtful),
            ),
        ];
        for (name, pr, to_validate, expected) in cases {
            let index = simple_index(std::slice::from_ref(&pr));
            let result = match_address(
                &pr,
                &index,
                &rqa,
                to_validate,
                &SimpleIndex::new(),
                &HashMap::new(),
            );
            assert_eq!(result.map(|(_, in_dgeq)| in_dgeq), expected, "{name}");
        }
    }

    #[test]
    fn test_range_summary_add() {
        use Unmatched::*;
        /// (name, civic number of the range 7 à 19, why not combined, in the DGEQ, in OSM, kept, expected
        /// candidate sources, expected warning)
        type Case<'a> = (
            &'a str,
            i32,
            Unmatched,
            Option<bool>,
            bool,
            bool,
            Option<Vec<&'a str>>,
            bool,
        );
        let cases: Vec<Case> = vec![
            ("only in PR", 11, NotInRqa, None, false, false, None, false),
            (
                "bound",
                19,
                NotInRqa,
                None,
                false,
                false,
                Some(vec!["borne_pr"]),
                false,
            ),
            (
                "in DGEQ",
                13,
                NotInRqa,
                Some(true),
                false,
                false,
                Some(vec!["dgeq"]),
                false,
            ),
            (
                "in OSM",
                15,
                NotInRqa,
                None,
                true,
                false,
                Some(vec!["osm"]),
                false,
            ),
            ("kept", 11, NotInRqa, None, false, true, Some(vec![]), false),
            (
                "suffix in DGEQ",
                13,
                NotInRqa,
                Some(false),
                false,
                false,
                None,
                true,
            ),
            (
                "suffix in RQA",
                13,
                NotSimple,
                None,
                false,
                false,
                None,
                true,
            ),
        ];
        for (name, civic, reason, in_dgeq, in_osm, kept, sources, warning) in cases {
            let address = pr::range_address(7, 19);
            let range = address.range.unwrap();
            let mut summary = RangeSummary::new(&address, range, &[]);
            assert_eq!(
                summary.add(civic, reason, in_dgeq, in_osm, kept),
                kept,
                "{name}"
            );
            let candidate = summary.candidates.first();
            assert_eq!(
                candidate.map(|c| c["sources"].clone()),
                sources.as_ref().map(|sources| json!(sources)),
                "{name}"
            );
            assert_eq!(summary.suffix_or_unit, warning, "{name}: warning");
            assert_eq!(
                summary
                    .feature(&|_, _, _| json!({"properties": {}}))
                    .is_some(),
                sources.is_some() || warning,
                "{name}: feature"
            );
        }
    }
}
