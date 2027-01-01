//! RQA addresses of the map: street keys, units and points

use super::*;
use crate::db::combined::address_decisions::ForcedOsm;
use crate::db::end_dates::is_ended_sql;
use shared::utils::format_postal_code_with_space;
use std::collections::hash_map::Entry;

/// (longitude, latitude) of a RQA address, by street key and civic number: the point of the address without unit, else
/// of its unit with the smallest RQA id (see `rqa_addresses`)
pub(in crate::db::combined) type RqaPoints = HashMap<(String, i32), (f64, f64)>;

/// `identifiant_unique_adresse` of the RQA address of each point of `RqaPoints`
pub(in crate::db::combined) type RqaPointIds = HashMap<(String, i32), String>;

/// Sorted RQA unit numbers, by street key and civic number
pub(in crate::db::combined) type RqaUnits = HashMap<(String, i32), Vec<String>>;

/// RQA units with their own point (`Étalement Horizontal`, e.g. chalets or mobile homes on the same property), with
/// their (longitude, latitude), by street key and civic number
pub(in crate::db::combined) type RqaHorizontalUnits =
    HashMap<(String, i32), Vec<(String, f64, f64)>>;

/// RQA postal codes, with a space, sorted, by street key and civic number (several for the units of some
/// buildings)
pub(in crate::db::combined) type RqaPostalCodes = HashMap<(String, i32), Vec<String>>;

/// Current RQA addresses of a municipality, see `rqa_addresses`
pub(in crate::db::combined) struct RqaAddresses {
    pub(in crate::db::combined) addresses: Vec<KeyedAddress>,
    /// Distinct street names (see `rqa_section_name_sql`)
    pub(in crate::db::combined) names: HashSet<String>,
    pub(in crate::db::combined) points: RqaPoints,
    pub(in crate::db::combined) point_ids: RqaPointIds,
    /// Units at the same point as their civic number (`Étalement Vertical` or without type), combined on the
    /// property registry point
    pub(in crate::db::combined) units: RqaUnits,
    pub(in crate::db::combined) horizontal_units: RqaHorizontalUnits,
    pub(in crate::db::combined) postal_codes: RqaPostalCodes,
    /// (Street key, civic number) without postal code, decided by hand (see `AddressAction::NoPostalCode`)
    pub(in crate::db::combined) without_postal_code: HashSet<(String, i32)>,
    /// (Street key, civic number, civic suffix of one letter) whose OSM address is at the right place, decided by hand
    /// (see `AddressAction::ConfirmOsmPlace`)
    pub(super) with_confirmed_osm_place: HashSet<(String, i32, Option<String>)>,
    /// Those with an invalid civic suffix to validate (see `corrected_units`)
    pub(in crate::db::combined) to_validate: ToValidate,
    /// Street keys of the RQA addresses by (matricule of their assessment unit, civic number)
    pub(in crate::db::combined) keys_by_unit: KeysByUnit,
    /// (Street key, civic number) with a RQA address without matricule
    pub(in crate::db::combined) without_matricule: HashSet<(String, i32)>,
    /// (Street key, civic number) with a RQA address without civic suffix nor unit
    pub(in crate::db::combined) without_unit: HashSet<(String, i32)>,
    /// Those whose civic suffix makes a distinct address (see `separate_suffixes`)
    pub(in crate::db::combined) suffixes: RqaSuffixes,
}

/// RQA address whose civic suffix makes a distinct address (see `separate_suffixes`)
pub(in crate::db::combined) struct RqaSuffix {
    /// Uppercase civic suffix
    pub(in crate::db::combined) suffix: String,
    /// Sorted unit numbers of the RQA addresses with its civic suffix and a unit (2-260B): the units of this
    /// address, not those of the address without civic suffix
    pub(in crate::db::combined) units: Vec<String>,
    /// `identifiant_unique_adresse`
    pub(in crate::db::combined) id: String,
    /// (longitude, latitude) of its RQA point when it is not the one of its civic number (see `RqaPoints`): the
    /// address is then on its own point, not on the one of the property registry unit
    pub(in crate::db::combined) own_point: Option<(f64, f64)>,
    /// (longitude, latitude) of its point moved by hand on its door (see `move_rqa_address`)
    pub(in crate::db::combined) moved: Option<(f64, f64)>,
    /// OSM address accepted as it is by hand for it (see `AddressAction::ForceOsm`)
    pub(in crate::db::combined) forced_osm: Option<ForcedOsm>,
    /// Reason of the OSM address accepted as it is
    pub(in crate::db::combined) forced_osm_reason: Option<String>,
}

/// RQA addresses whose civic suffix makes a distinct address, sorted by suffix, by street key and civic number
pub(in crate::db::combined) type RqaSuffixes = HashMap<(String, i32), Vec<RqaSuffix>>;

/// RQA street keys by (assessment unit matricule, civic number)
pub(in crate::db::combined) type KeysByUnit = HashMap<(String, i32), Vec<String>>;

/// Largest distance, in metres, between the points of two property registry units of the same building (e.g. an
/// office and the telecommunication equipment of its building, 4 m apart at 399 Route 199): the RQA address of one
/// is then the address of both. Chosen by us: the points of the units of a building are within a few metres, those
/// of two buildings of a lot (a house and a campground) are farther.
pub(super) const MAX_SAME_BUILDING_DISTANCE_M: f64 = 10.0;

/// (`id_provinc`, longitude, latitude) of the property registry units with an address at a civic number which are
/// the matricule of a RQA address, by the street key and civic number of this RQA address
type LinkedUnits<'a> = HashMap<(String, i32), Vec<(&'a str, f64, f64)>>;

/// Property registry unit with an address at a civic number of a street, whose RQA addresses are looked for (see
/// `UnitLinks`)
pub(super) struct PrUnit<'a> {
    /// `id_provinc` of the unit and of those of its building merged with it (see `PrAddress::unit_ids`)
    pub(super) ids: Vec<&'a str>,
    /// (longitude, latitude)
    pub(super) point: (f64, f64),
    /// OSM has the address on the point of the unit: the address is the one of its building too, whatever the unit of
    /// the matricule of its RQA addresses (e.g. the reception of a campground, with the address of the house)
    pub(super) in_osm: bool,
    /// The units have their own door, among several at the civic number (see `merge_building_units`): their address is
    /// not the one of another unit
    pub(super) is_distinct_door: bool,
}

/// Links by matricule between the RQA addresses and the property registry units of a municipality: which unit a
/// RQA address is the address of, when several units have the same civic number on a street (e.g. a house and a
/// campground on the same lot)
pub(super) struct UnitLinks<'a> {
    keys_by_unit: &'a KeysByUnit,
    without_matricule: &'a HashSet<(String, i32)>,
    linked: LinkedUnits<'a>,
}

impl<'a> UnitLinks<'a> {
    /// * `addresses` - Property registry addresses of the municipality
    /// * `keys_by_unit` - Street keys of the RQA addresses by matricule and civic number
    /// * `without_matricule` - (Street key, civic number) with a RQA address without matricule
    pub(super) fn new(
        addresses: &'a [PrAddress],
        keys_by_unit: &'a KeysByUnit,
        without_matricule: &'a HashSet<(String, i32)>,
    ) -> Self {
        let mut linked = LinkedUnits::new();
        for address in addresses.iter().filter(|a| a.rqa_id.is_none()) {
            for key in address
                .unit_ids()
                .filter_map(|id| keys_by_unit.get(&(pr_matricule(id).to_string(), address.civic)))
                .flatten()
            {
                linked
                    .entry((key.clone(), address.civic))
                    .or_default()
                    .push((&address.id_provinc, address.lon, address.lat));
            }
        }
        Self {
            keys_by_unit,
            without_matricule,
            linked,
        }
    }

    /// Whether the RQA addresses at `civic` on the street `key` have the matricules of other property registry
    /// units than `ids`: each one has a matricule, none is the one of these units, and one is the one of
    /// another unit with an address at this civic number. Without matricule in the RQA, or when none is one of these
    /// units (the RQA can keep the matricules of a previous roll), the unit of the RQA addresses is unknown: false.
    fn linked_to_other_units(&self, key: &str, civic: i32, ids: &[&str]) -> bool {
        let at = (key.to_string(), civic);
        !self.without_matricule.contains(&at)
            && self.linked.contains_key(&at)
            && !ids.iter().any(|id| {
                self.keys_by_unit
                    .get(&(pr_matricule(id).to_string(), civic))
                    .is_some_and(|keys| keys.iter().any(|unit_key| unit_key == key))
            })
    }

    /// Other property registry unit (`id_provinc`) with the same address as `unit`, whose RQA addresses at `civic` on
    /// the street `key` are then also those of `unit`: the RQA addresses have the matricules of other units only (see
    /// `linked_to_other_units`), one of them in the same building, within `MAX_SAME_BUILDING_DISTANCE_M`, or at any
    /// distance when OSM has the address on the point of `unit` (see `PrUnit::in_osm`). The closest one, none
    /// otherwise, nor for a distinct door (see `PrUnit::is_distinct_door`).
    pub(super) fn same_address_unit(
        &self,
        key: &str,
        civic: i32,
        unit: &PrUnit,
    ) -> Option<&'a str> {
        if unit.is_distinct_door || !self.linked_to_other_units(key, civic, &unit.ids) {
            return None;
        }
        let (lon, lat) = unit.point;
        self.linked
            .get(&(key.to_string(), civic))?
            .iter()
            .map(|&(other, other_lon, other_lat)| {
                (other, distance_meters(lat, lon, other_lat, other_lon))
            })
            .filter(|(_, distance)| unit.in_osm || *distance <= MAX_SAME_BUILDING_DISTANCE_M)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(other, _)| other)
    }

    /// Whether the RQA addresses at `civic` on the street `key` are those of other property registry units than
    /// `unit` (see `linked_to_other_units`), none of them with the same address (see `same_address_unit`)
    pub(super) fn of_other_units(&self, key: &str, civic: i32, unit: &PrUnit) -> bool {
        self.linked_to_other_units(key, civic, &unit.ids)
            && self.same_address_unit(key, civic, unit).is_none()
    }
}

/// Street keys of a property registry address at `civic`: its own, followed by those of the RQA addresses whose
/// matricule is its unit with the same civic number when the civic number is not in the RQA on its own keys (a
/// street spelled differently in the property registry, or a street in sections without a link)
pub(super) fn with_matricule_keys(
    keys: &[String],
    civic: i32,
    rqa: &SimpleIndex,
    matricule_keys: Option<&Vec<String>>,
) -> Vec<String> {
    let mut all = keys.to_vec();
    if !keys
        .iter()
        .any(|key| rqa.contains_key(&(key.clone(), civic)))
    {
        all.extend(
            matricule_keys
                .into_iter()
                .flatten()
                .filter(|key| !keys.contains(key))
                .cloned(),
        );
    }
    all
}

/// Sorts the street keys of a property registry address at `civic` and `point` (longitude, latitude): those of the
/// RQA addresses at this civic number from the closest one, then the others in alphabetical order. The first key
/// found in the RQA is the one used: of homonym streets of a municipality (e.g. `Rue Cherrier (Montréal)` and
/// `Rue Cherrier (L'Île-Bizard)`), the closest one.
pub(super) fn sort_keys_by_rqa_distance(
    keys: &mut [String],
    civic: i32,
    (lon, lat): (f64, f64),
    points: &RqaPoints,
) {
    let distance = |key: &String| {
        points
            .get(&(key.clone(), civic))
            .map(|&(rqa_lon, rqa_lat)| distance_meters(lat, lon, rqa_lat, rqa_lon))
    };
    keys.sort_by(|a, b| match (distance(a), distance(b)) {
        (Some(da), Some(db)) => da.total_cmp(&db).then_with(|| a.cmp(b)),
        (da, db) => db.is_some().cmp(&da.is_some()).then_with(|| a.cmp(b)),
    });
}

/// RQA units at a street key and civic number, on its point or their own point, none when without units
pub(in crate::db::combined) fn all_units(
    units: &RqaUnits,
    horizontal_units: &RqaHorizontalUnits,
    key: &(String, i32),
) -> Option<Vec<String>> {
    let mut all: Vec<String> = units.get(key).cloned().unwrap_or_default();
    all.extend(
        horizontal_units
            .get(key)
            .into_iter()
            .flatten()
            .map(|(unit, ..)| unit.clone()),
    );
    (!all.is_empty()).then_some(all)
}

/// Unit numbers in numeric order, then the others in alphabetical order, without duplicates
pub(super) fn sort_units(units: &mut Vec<String>) {
    units.sort_by_key(|unit| (unit.parse::<u32>().map_err(|_| unit.clone()), unit.clone()));
    units.dedup();
}

/// Current RQA addresses of the municipality with the civic numbers, simple when without
/// civic suffix (the units of a building are combined) or when their civic suffix makes a distinct address (see
/// `separate_suffixes`). A civic suffix of one letter also makes a distinct address when the property registry
/// confirms it: the unit of the matricule of the RQA address has an address with this civic number and this
/// suffix (1234A and 1234B, two houses, without address 1234).
///
/// * `code` - Municipality code
/// * `civics` - Civic numbers of the addresses
/// * `pr_suffixes` - (Matricule, civic number, uppercase civic suffix) of the property registry addresses with a
///   civic suffix which makes a distinct address (see `pr_suffix_addresses`)
pub(in crate::db::combined) async fn rqa_addresses(
    code: i32,
    civics: &[i32],
    pr_suffixes: &HashSet<(String, i32, String)>,
) -> Result<RqaAddresses> {
    // Ordered for the point of each address (see `RqaPoints`), the first one being kept: an address without civic
    // suffix before those with one.
    // `IN (SELECT unnest(...))` is a hashed semi-join: `= ANY($2)` reads the whole array (hundreds of
    // thousands of civic numbers in a city) for each row once the prepared statement has a generic plan
    let rows = sqlx::query(&format!(
        "SELECT {name} AS name, numero_municipal AS civic, {unit} AS unit, \
         {suffix} AS suffix, identifiant_unique_adresse AS id, \
         (SELECT ST_X(d.moved_geog::geometry) FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse AND NOT {revalidate}) AS moved_lon, \
         (SELECT ST_Y(d.moved_geog::geometry) FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse AND NOT {revalidate}) AS moved_lat, \
         (SELECT d.forced_osm_id FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse) AS forced_osm_id, \
         (SELECT d.forced_osm_version FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse) AS forced_osm_version, \
         (SELECT d.forced_osm_reason FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse) AS forced_osm_reason, \
         COALESCE({invalid}, false) AND {decision} NOT IN ('unit', 'suffix') AS to_validate, \
         type_unite = 'Étalement Horizontal' AS horizontal, \
         ST_X(geog::geometry) AS lon, ST_Y(geog::geometry) AS lat, \
         matricule_unite_evaluation AS matricule, NULLIF(code_postal, '') AS postal_code, \
         EXISTS (SELECT 1 FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse AND d.no_postal_code) AS no_postal_code, \
         EXISTS (SELECT 1 FROM {decisions} d WHERE d.source = 'rqa' \
             AND d.source_id = a.identifiant_unique_adresse AND d.osm_place_confirmed) AS osm_place_confirmed \
         FROM {table} a {section} WHERE municipality_code = $1 AND NOT {ended} \
         AND numero_municipal IN (SELECT unnest($2::int[])) AND odonyme_recompose_normal IS NOT NULL \
         ORDER BY {suffix} IS NOT NULL, {unit} IS NOT NULL, identifiant_unique_adresse",
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "$1"),
        unit = unit_sql("a"),
        suffix = civic_suffix_sql("a"),
        invalid = invalid_suffix_sql("a"),
        decision = decision_sql("a"),
        ended = is_ended_sql("date_fin"),
        table = get_full_rqa_table(),
        decisions = crate::db::combined::connection::get_full_combined_address_decisions_table(),
        revalidate = crate::db::combined::decision_versions::revalidate_sql("d"),
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let names: HashSet<String> = rows.iter().map(|r| r.get::<String, _>("name")).collect();
    // Parsing a street name is costly: one key per distinct name, not per address
    let keys: HashMap<&String, String> = names
        .iter()
        .map(|name| (name, street_key(name, code)))
        .collect();
    let key_of = |r: &sqlx::postgres::PgRow| keys[&r.get::<String, _>("name")].clone();
    let mut points = RqaPoints::new();
    let mut point_ids = RqaPointIds::new();
    let mut units = RqaUnits::new();
    let mut horizontal_units = RqaHorizontalUnits::new();
    let mut postal_codes = RqaPostalCodes::new();
    let mut without_postal_code = HashSet::new();
    let mut with_confirmed_osm_place = HashSet::new();
    let mut to_validate = ToValidate::new();
    let mut keys_by_unit = KeysByUnit::new();
    let mut without_matricule = HashSet::new();
    let suffix_rows: Vec<(String, i32, Option<String>, bool)> = rows
        .iter()
        .map(|r| {
            let unit: Option<String> = r.get("unit");
            (key_of(r), r.get("civic"), r.get("suffix"), unit.is_some())
        })
        .collect();
    let without_unit = suffix_rows
        .iter()
        .filter(|(_, _, suffix, has_unit)| suffix.is_none() && !has_unit)
        .map(|(key, civic, ..)| (key.clone(), *civic))
        .collect();
    let mut separate = separate_suffixes(
        suffix_rows
            .iter()
            .map(|(key, civic, suffix, unit)| (key.as_str(), *civic, suffix.as_deref(), *unit)),
    );
    // With the civic suffixes of the addresses of the property registry units of their matricule
    for (r, (key, civic, suffix, has_unit)) in rows.iter().zip(&suffix_rows) {
        let confirmed = letter_suffix(suffix.as_deref(), *has_unit).filter(|letter| {
            r.get::<Option<String>, _>("matricule")
                .is_some_and(|matricule| pr_suffixes.contains(&(matricule, *civic, letter.clone())))
        });
        if let Some(letter) = confirmed {
            let letters = separate.entry((key.clone(), *civic)).or_default();
            if !letters.contains(&letter) {
                letters.push(letter);
                letters.sort();
            }
        }
    }
    // Whether the civic suffix of a row is the one of a distinct address, with or without unit
    let has_separate_suffix = |r: &sqlx::postgres::PgRow| {
        let suffix: Option<String> = r.get("suffix");
        is_separate_suffix(
            &separate,
            &key_of(r),
            r.get("civic"),
            suffix.as_deref(),
            false,
        )
    };
    // Units of the distinct addresses, by street key, civic number and uppercase civic suffix
    let mut suffix_units: HashMap<(String, i32, String), Vec<String>> = HashMap::new();
    for r in &rows {
        if let Some(matricule) = r.get::<Option<String>, _>("matricule") {
            let key = key_of(r);
            let unit_keys = keys_by_unit.entry((matricule, r.get("civic"))).or_default();
            if !unit_keys.contains(&key) {
                unit_keys.push(key);
            }
        } else {
            without_matricule.insert((key_of(r), r.get("civic")));
        }
        if let Some(postal_code) = r.get::<Option<String>, _>("postal_code") {
            postal_codes
                .entry((key_of(r), r.get("civic")))
                .or_default()
                .push(format_postal_code_with_space(&postal_code));
        }
        if r.get("no_postal_code") {
            without_postal_code.insert((key_of(r), r.get("civic")));
        }
        if r.get("osm_place_confirmed") {
            let suffix = letter_suffix(
                r.get::<Option<String>, _>("suffix").as_deref(),
                r.get::<Option<String>, _>("unit").is_some(),
            );
            with_confirmed_osm_place.insert((key_of(r), r.get("civic"), suffix));
        }
        if r.get("to_validate") {
            to_validate.insert((key_of(r), r.get("civic")));
        }
        let lon_lat: (Option<f64>, Option<f64>) = (r.get("lon"), r.get("lat"));
        if let Some(unit) = r.get::<Option<String>, _>("unit") {
            let key = (key_of(r), r.get("civic"));
            match (r.get::<Option<bool>, _>("horizontal"), lon_lat) {
                _ if has_separate_suffix(r) => {
                    let suffix: String = r.get("suffix");
                    suffix_units
                        .entry((key.0, key.1, suffix.to_ascii_uppercase()))
                        .or_default()
                        .push(unit)
                }
                (Some(true), (Some(lon), Some(lat))) => horizontal_units
                    .entry(key)
                    .or_default()
                    .push((unit, lon, lat)),
                _ => units.entry(key).or_default().push(unit),
            }
        }
        if let (Some(lon), Some(lat)) = lon_lat {
            let key = (key_of(r), r.get("civic"));
            if let Entry::Vacant(point) = points.entry(key) {
                point_ids.insert(point.key().clone(), r.get("id"));
                point.insert((lon, lat));
            }
        }
    }
    let mut suffixes = RqaSuffixes::new();
    for (r, (key, civic, suffix, unit)) in rows.iter().zip(&suffix_rows) {
        if !is_separate_suffix(&separate, key, *civic, suffix.as_deref(), *unit) {
            continue;
        }
        let suffix = suffix.as_deref().unwrap_or_default().to_ascii_uppercase();
        let civic_suffixes = suffixes.entry((key.clone(), *civic)).or_default();
        if civic_suffixes.iter().any(|other| other.suffix == suffix) {
            continue;
        }
        let lon_lat: (Option<f64>, Option<f64>) = (r.get("lon"), r.get("lat"));
        let own_point = lon_lat
            .0
            .zip(lon_lat.1)
            .filter(|point| points.get(&(key.clone(), *civic)) != Some(point));
        let mut units = suffix_units
            .remove(&(key.clone(), *civic, suffix.clone()))
            .unwrap_or_default();
        sort_units(&mut units);
        civic_suffixes.push(RqaSuffix {
            suffix,
            units,
            id: r.get("id"),
            own_point,
            moved: r
                .get::<Option<f64>, _>("moved_lon")
                .zip(r.get::<Option<f64>, _>("moved_lat")),
            forced_osm: r
                .get::<Option<String>, _>("forced_osm_id")
                .zip(r.get::<Option<String>, _>("forced_osm_version"))
                .map(|(osm_id, version)| ForcedOsm { osm_id, version }),
            forced_osm_reason: r.get("forced_osm_reason"),
        });
    }
    suffixes
        .values_mut()
        .for_each(|civic_suffixes| civic_suffixes.sort_by(|a, b| a.suffix.cmp(&b.suffix)));
    let addresses = suffix_rows
        .iter()
        .map(|(key, civic, suffix, _)| KeyedAddress {
            keys: vec![key.clone()],
            civic: *civic,
            // A unit of a distinct address is simple as its address
            simple: suffix.is_none()
                || is_separate_suffix(&separate, key, *civic, suffix.as_deref(), false),
        })
        .collect();
    units.values_mut().for_each(sort_units);
    postal_codes.values_mut().for_each(|codes| {
        codes.sort();
        codes.dedup();
    });
    Ok(RqaAddresses {
        addresses,
        names,
        points,
        point_ids,
        units,
        horizontal_units,
        postal_codes,
        without_postal_code,
        with_confirmed_osm_place,
        to_validate,
        keys_by_unit,
        without_matricule,
        without_unit,
        suffixes,
    })
}

/// Current RQA address in bounds, see `rqa_in_bounds`
pub(super) struct RqaInBounds {
    pub(super) id: String,
    pub(super) civic: i32,
    /// Civic number with its corrected suffix and unit, e.g. `2-38` or `38A`
    pub(super) label: String,
    /// Its civic suffix when it makes a distinct address once accepted by hand (see `letter_suffix`)
    pub(super) letter_suffix: Option<String>,
    /// Without civic suffix nor unit
    pub(super) plain: bool,
    pub(super) name: String,
    pub(super) matricule: Option<String>,
    /// Decision taken by hand, none for a postponed address to validate again (see `decision_versions`)
    pub(super) decision: Option<String>,
    /// Postponed address whose RQA address changed since, to validate again
    pub(super) revalidate: bool,
    pub(super) report: bool,
    /// Reported to the MAMH: the property registry lacks its address (see `AddressAction::ReportMamh`)
    pub(super) report_mamh: bool,
    /// Reason of its action
    pub(super) reason: Option<String>,
    /// Reason of its report to the RQA
    pub(super) report_reason: Option<String>,
    /// Reason of its report to the MAMH
    pub(super) report_mamh_reason: Option<String>,
    /// (longitude, latitude) of its point moved by hand on its door (see `move_rqa_address`), none for an address
    /// to validate again
    pub(super) moved: Option<(f64, f64)>,
    /// Category of its use (`categorie` of the RQA), see `VACANT_LOT_CATEGORY`
    pub(super) category: Option<String>,
    pub(super) lon: f64,
    pub(super) lat: f64,
}

/// Category of the RQA addresses on a vacant lot (`categorie`, derived from the use code of the assessment roll
/// with the classification of the MAMH: Guide d'utilisation du RQA, MRNF,
/// references/rqa/Guide_d_utilisation_RQA.pdf)
const VACANT_LOT_CATEGORY: &str = "TEVA";

/// Whether a RQA address without property registry address is ignored automatically, without a saved decision:
/// on a vacant lot (see `VACANT_LOT_CATEGORY`) and not in OSM, no source has a building for it
///
/// * `category` - Category of the RQA address
/// * `decided` - Whether a decision was taken by hand on the address, which comes first
/// * `in_osm` - Whether OSM has an address with its civic number on its street
pub(super) fn is_ignored_automatically(
    category: Option<&str>,
    decided: bool,
    in_osm: bool,
) -> bool {
    !decided && !in_osm && category == Some(VACANT_LOT_CATEGORY)
}

/// Current RQA addresses of the municipality in the area (its bounds, or the whole municipality), with their
/// decision taken by hand
pub(super) async fn rqa_in_bounds(code: i32, area: Area) -> Result<Vec<RqaInBounds>> {
    let in_bounds = match area {
        Area::Bounds(..) => "AND a.geog && ST_MakeEnvelope($2, $3, $4, $5, 4326)::geography",
        Area::Municipality(_) => "",
    };
    let sql = format!(
        "SELECT a.identifiant_unique_adresse AS id, a.numero_municipal AS civic, \
         concat_ws('-', {unit}, a.numero_municipal::text || COALESCE({suffix}, '')) AS label, \
         {suffix} AS suffix, {unit} IS NOT NULL AS has_unit, \
         {name} AS name, a.matricule_unite_evaluation AS matricule, \
         CASE WHEN {revalidate} THEN NULL ELSE d.action::text END AS decision, \
         {revalidate} AS revalidate, COALESCE(d.report, false) AS report, \
         COALESCE(d.report_mamh, false) AS report_mamh, d.reason, d.report_reason, d.report_mamh_reason, \
         CASE WHEN NOT {revalidate} THEN ST_X(d.moved_geog::geometry) END AS moved_lon, \
         CASE WHEN NOT {revalidate} THEN ST_Y(d.moved_geog::geometry) END AS moved_lat, \
         a.categorie AS category, ST_X(a.geog::geometry) AS lon, ST_Y(a.geog::geometry) AS lat \
         FROM {table} a \
         LEFT JOIN {decisions} d ON d.source = 'rqa' AND d.source_id = a.identifiant_unique_adresse \
         {section} WHERE a.municipality_code = $1 AND NOT {ended} {in_bounds} \
         AND a.numero_municipal IS NOT NULL AND a.odonyme_recompose_normal IS NOT NULL",
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "$1"),
        unit = unit_sql("a"),
        suffix = civic_suffix_sql("a"),
        table = get_full_rqa_table(),
        decisions = crate::db::combined::connection::get_full_combined_address_decisions_table(),
        revalidate = crate::db::combined::decision_versions::revalidate_sql("d"),
    );
    let query = sqlx::query(&sql).bind(code);
    let query = match area {
        Area::Bounds(bounds, _) => bounds
            .into_iter()
            .fold(query, |query, value| query.bind(value)),
        Area::Municipality(_) => query,
    };
    let rows = query.fetch_all(&get_shared_pool().await).await?;
    Ok(rows
        .iter()
        .map(|r| RqaInBounds {
            id: r.get("id"),
            civic: r.get("civic"),
            label: r.get("label"),
            letter_suffix: letter_suffix(
                r.get::<Option<String>, _>("suffix").as_deref(),
                r.get("has_unit"),
            ),
            plain: r.get::<Option<String>, _>("suffix").is_none() && !r.get::<bool, _>("has_unit"),
            name: r.get("name"),
            matricule: r.get("matricule"),
            decision: r.get("decision"),
            revalidate: r.get("revalidate"),
            report: r.get("report"),
            report_mamh: r.get("report_mamh"),
            reason: r.get("reason"),
            report_reason: r.get("report_reason"),
            report_mamh_reason: r.get("report_mamh_reason"),
            moved: r
                .get::<Option<f64>, _>("moved_lon")
                .zip(r.get::<Option<f64>, _>("moved_lat")),
            category: r.get("category"),
            lon: r.get("lon"),
            lat: r.get("lat"),
        })
        .collect())
}

/// Street key of the current RQA addresses of the municipality with these ids, by id: the street of a property
/// registry address whose RQA address on another street name is accepted by hand (see
/// `AddressAction::AcceptRqaStreet`)
///
/// * `code` - Municipality code
/// * `ids` - `identifiant_unique_adresse` of the RQA addresses
pub(super) async fn accepted_rqa_street_keys(
    code: i32,
    ids: &[&String],
) -> Result<HashMap<String, String>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query(&format!(
        "SELECT a.identifiant_unique_adresse, {name} FROM {table} a {section} \
         WHERE a.municipality_code = $1 AND NOT {ended} \
         AND a.identifiant_unique_adresse IN (SELECT unnest($2::text[]))",
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "$1"),
        table = get_full_rqa_table(),
    ))
    .bind(code)
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| (row.get(0), street_key(&row.get::<String, _>(1), code)))
        .collect())
}

/// Set the RQA address proposed for each property registry address missing in the RQA on its street
/// (`Unmatched::NotInRqa`): the closest current RQA address of its municipality with its civic number, on another
/// street name, within `MAX_UNMOVED_OSM_DISTANCE_M` of the point of its unit (the RQA points are not on the doors),
/// with its id (`rqa_candidat`), its street name (`rue_rqa_candidate`) and its distance in metres
/// (`distance_rqa_candidat_m`). It is its RQA address when the street name is wrong in the property registry: to
/// accept by hand (see `AddressAction::AcceptRqaStreet`).
///
/// * `features` - Features of the address validation
pub(super) async fn set_rqa_candidates(features: &mut [Value]) -> Result<()> {
    let missing: Vec<(usize, i64, i64, f64, f64)> = features
        .iter()
        .enumerate()
        .filter_map(|(index, feature)| {
            let properties = &feature["properties"];
            let coordinates = &feature["geometry"]["coordinates"];
            (properties["raison"] == json!(Unmatched::NotInRqa)).then_some(())?;
            Some((
                index,
                properties["code"].as_i64()?,
                properties["numero"].as_i64()?,
                coordinates[0].as_f64()?,
                coordinates[1].as_f64()?,
            ))
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let column = |value: fn(&(usize, i64, i64, f64, f64)) -> f64| -> Vec<f64> {
        missing.iter().map(value).collect()
    };
    let rows = sqlx::query(&format!(
        "SELECT m.position, r.id, r.name, r.distance \
         FROM unnest($1::float8[], $2::float8[], $3::float8[], $4::float8[]) \
             WITH ORDINALITY AS m(code, civic, lon, lat, position) \
         CROSS JOIN LATERAL (SELECT a.identifiant_unique_adresse AS id, {name} AS name, \
                 ST_Distance(a.geog, ST_Point(m.lon, m.lat, 4326)::geography) AS distance \
             FROM {table} a {section} \
             WHERE a.municipality_code = m.code::int AND a.numero_municipal = m.civic::int \
             AND NOT {ended} AND a.odonyme_recompose_normal IS NOT NULL \
             AND ST_DWithin(a.geog, ST_Point(m.lon, m.lat, 4326)::geography, $5) \
             ORDER BY distance LIMIT 1) r",
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "m.code::int"),
        table = get_full_rqa_table(),
    ))
    .bind(column(|m| m.1 as f64))
    .bind(column(|m| m.2 as f64))
    .bind(column(|m| m.3))
    .bind(column(|m| m.4))
    .bind(MAX_UNMOVED_OSM_DISTANCE_M)
    .fetch_all(&get_shared_pool().await)
    .await?;
    for row in &rows {
        let position: i64 = row.get(0);
        let properties = &mut features[missing[position as usize - 1].0]["properties"];
        properties["rqa_candidat"] = json!(row.get::<String, _>(1));
        properties["rue_rqa_candidate"] = json!(row.get::<String, _>(2));
        properties["distance_rqa_candidat_m"] = json!(row.get::<f64, _>(3).round());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unit_links_of_other_units() {
        const HOUSE: &str = "01023745228371900000000";
        const CAMPGROUND: &str = "01023745228371900000001";
        let key = "chemin du rivage";
        // The house, and the campground about 110 m north of it, else about 4 m
        const HOUSE_POINT: (f64, f64) = (-61.5, 47.5);
        const FAR_POINT: (f64, f64) = (-61.5, 47.501);
        const NEAR_POINT: (f64, f64) = (-61.5, 47.50004);
        let unit = |id_provinc: &str, (lon, lat): (f64, f64)| {
            let mut address = pr::range_address(87, 87);
            address.id_provinc = id_provinc.to_string();
            (address.lon, address.lat) = (lon, lat);
            address
        };
        let at = |key: &str, civic: i32| (key.to_string(), civic);
        // (description, RQA addresses with a matricule: unit, civic number and street key; whether a RQA address at
        // 87 on the street has no matricule; point of the campground; expected for the house and for the campground)
        type Rqa<'a> = Vec<(&'a str, i32, &'a str)>;
        type Case<'a> = (&'a str, Rqa<'a>, bool, (f64, f64), bool, bool);
        let cases: Vec<Case> = vec![
            (
                "RQA address of the house",
                vec![(HOUSE, 87, key)],
                false,
                FAR_POINT,
                false,
                true,
            ),
            (
                "RQA address of the house, the other unit in its building",
                vec![(HOUSE, 87, key)],
                false,
                NEAR_POINT,
                false,
                false,
            ),
            (
                "RQA address of each unit",
                vec![(HOUSE, 87, key), (CAMPGROUND, 87, key)],
                false,
                FAR_POINT,
                false,
                false,
            ),
            (
                "another RQA address without matricule",
                vec![(HOUSE, 87, key)],
                true,
                FAR_POINT,
                false,
                false,
            ),
            (
                "RQA matricule of no unit",
                vec![("01023999999999999999999", 87, key)],
                false,
                FAR_POINT,
                false,
                false,
            ),
            (
                "RQA without matricule",
                vec![],
                true,
                FAR_POINT,
                false,
                false,
            ),
            (
                "RQA address of the house at another civic number",
                vec![(HOUSE, 89, key)],
                false,
                FAR_POINT,
                false,
                false,
            ),
            (
                "RQA address of the house on another street",
                vec![(HOUSE, 87, "chemin edgar-thorne")],
                false,
                FAR_POINT,
                false,
                false,
            ),
        ];
        for (
            description,
            rqa,
            has_address_without_matricule,
            campground_point,
            house,
            campground,
        ) in cases
        {
            let addresses = [unit(HOUSE, HOUSE_POINT), unit(CAMPGROUND, campground_point)];
            let mut keys_by_unit = KeysByUnit::new();
            for (id_provinc, civic, rqa_key) in rqa {
                keys_by_unit
                    .entry((pr_matricule(id_provinc).to_string(), civic))
                    .or_default()
                    .push(rqa_key.to_string());
            }
            let without_matricule: HashSet<(String, i32)> = has_address_without_matricule
                .then(|| at(key, 87))
                .into_iter()
                .collect();
            let links = UnitLinks::new(&addresses, &keys_by_unit, &without_matricule);
            let pr_unit = |id_provinc, point, in_osm| PrUnit {
                ids: vec![id_provinc],
                point,
                in_osm,
                is_distinct_door: false,
            };
            let house_unit = pr_unit(HOUSE, HOUSE_POINT, false);
            let campground_unit = pr_unit(CAMPGROUND, campground_point, false);
            assert_eq!(
                (
                    links.of_other_units(key, 87, &house_unit),
                    links.of_other_units(key, 87, &campground_unit)
                ),
                (house, campground),
                "{description}"
            );
            // The house is the unit of the building of the campground only when beside it
            let beside = campground_point == NEAR_POINT;
            assert_eq!(
                links.same_address_unit(key, 87, &campground_unit),
                beside.then_some(HOUSE),
                "{description}"
            );
            // With the address in OSM on its point, the campground has the address of the house at any distance
            let campground_in_osm = pr_unit(CAMPGROUND, campground_point, true);
            assert!(
                !links.of_other_units(key, 87, &campground_in_osm),
                "{description}, in OSM"
            );
            assert_eq!(
                links.same_address_unit(key, 87, &campground_in_osm),
                (beside || campground).then_some(HOUSE),
                "{description}, in OSM"
            );
        }
    }

    #[test]
    fn test_is_ignored_automatically() {
        // (label, category, decided, in OSM, expected)
        let cases = [
            ("vacant lot", Some("TEVA"), false, false, true),
            (
                "vacant lot with a decision",
                Some("TEVA"),
                true,
                false,
                false,
            ),
            ("vacant lot in OSM", Some("TEVA"), false, true, false),
            ("other category", Some("RESI"), false, false, false),
            ("no category", None, false, false, false),
        ];
        for (label, category, decided, in_osm, expected) in cases {
            assert_eq!(
                is_ignored_automatically(category, decided, in_osm),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_all_units() {
        let key = ("chemin park".to_string(), 38);
        let units = |list: &[&str]| -> RqaUnits {
            HashMap::from([(key.clone(), list.iter().map(|u| u.to_string()).collect())])
        };
        let horizontal = |list: &[&str]| -> RqaHorizontalUnits {
            HashMap::from([(
                key.clone(),
                list.iter().map(|u| (u.to_string(), 0.0, 0.0)).collect(),
            )])
        };
        let to_vec = |list: &[&str]| list.iter().map(|u| u.to_string()).collect::<Vec<_>>();
        let cases = [
            ("none", RqaUnits::new(), RqaHorizontalUnits::new(), None),
            (
                "vertical",
                units(&["1"]),
                RqaHorizontalUnits::new(),
                Some(to_vec(&["1"])),
            ),
            (
                "horizontal",
                RqaUnits::new(),
                horizontal(&["2"]),
                Some(to_vec(&["2"])),
            ),
            (
                "both",
                units(&["1"]),
                horizontal(&["2"]),
                Some(to_vec(&["1", "2"])),
            ),
        ];
        for (name, units, horizontal, expected) in cases {
            assert_eq!(all_units(&units, &horizontal, &key), expected, "{name}");
        }
    }

    #[test]
    fn test_sort_units() {
        let cases = [
            ("numeric order", vec!["10", "2", "1"], vec!["1", "2", "10"]),
            ("letters after", vec!["B", "3", "A"], vec!["3", "A", "B"]),
            ("duplicates", vec!["2", "1", "2"], vec!["1", "2"]),
        ];
        for (name, units, expected) in cases {
            let mut units: Vec<String> = units.into_iter().map(String::from).collect();
            sort_units(&mut units);
            assert_eq!(units, expected, "{name}");
        }
    }

    #[test]
    fn test_sort_keys_by_rqa_distance() {
        let keys = |list: &[&str]| list.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // RQA civic number 10 on rue a (near), rue b (far) and civic number 12 on rue c
        let points = RqaPoints::from([
            (("rue a".to_string(), 10), (-73.5, 45.5)),
            (("rue b".to_string(), 10), (-73.9, 45.5)),
            (("rue c".to_string(), 12), (-73.5, 45.5)),
        ]);
        // (label, keys, civic, expected keys)
        let cases = [
            (
                "closest first",
                keys(&["rue b", "rue a"]),
                10,
                keys(&["rue a", "rue b"]),
            ),
            (
                "in the RQA first",
                keys(&["rue c", "rue b"]),
                10,
                keys(&["rue b", "rue c"]),
            ),
            (
                "others alphabetical",
                keys(&["rue z", "rue c"]),
                10,
                keys(&["rue c", "rue z"]),
            ),
            (
                "other civic number",
                keys(&["rue c", "rue a"]),
                12,
                keys(&["rue c", "rue a"]),
            ),
        ];
        for (label, mut keys, civic, expected) in cases {
            sort_keys_by_rqa_distance(&mut keys, civic, (-73.51, 45.5), &points);
            assert_eq!(keys, expected, "{label}");
        }
    }

    #[test]
    fn test_with_matricule_keys() {
        let keys = |list: &[&str]| list.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // RQA civic number 10 on rue a and rue b
        let rqa = simple_index(&[
            KeyedAddress {
                keys: keys(&["rue a"]),
                civic: 10,
                simple: true,
            },
            KeyedAddress {
                keys: keys(&["rue b"]),
                civic: 10,
                simple: true,
            },
        ]);
        // (label, own keys, civic, keys of the RQA addresses of the unit, expected keys)
        let cases = [
            ("no matricule", keys(&["rue x"]), 10, None, keys(&["rue x"])),
            (
                "not in the RQA on its keys",
                keys(&["rue x"]),
                10,
                Some(keys(&["rue b"])),
                keys(&["rue x", "rue b"]),
            ),
            (
                "in the RQA on its keys",
                keys(&["rue a"]),
                10,
                Some(keys(&["rue b"])),
                keys(&["rue a"]),
            ),
            (
                "doubtful without keys",
                keys(&[]),
                10,
                Some(keys(&["rue a"])),
                keys(&["rue a"]),
            ),
            (
                "other civic number",
                keys(&["rue a"]),
                12,
                Some(keys(&["rue b"])),
                keys(&["rue a", "rue b"]),
            ),
        ];
        for (label, own, civic, matricule, expected) in cases {
            assert_eq!(
                with_matricule_keys(&own, civic, &rqa, matricule.as_ref()),
                expected,
                "{label}"
            );
        }
    }
}
