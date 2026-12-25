//! OSM addresses of the map: whether a combined address is already in OSM, and how to add it

use super::*;
use shared::config::normalize_latin_text;
use shared::types::address_validation::distance_meters;
use shared::utils::format_postal_code_with_space;

use crate::db::combined::address_decisions::ForcedOsm;
use crate::db::combined::decision_versions::osm_version_sql;
use crate::db::dgeq::connection::get_full_postal_codes_table;
use crate::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table, get_full_buildings_table,
    get_full_streets_table as get_full_osm_streets_table,
};
use crate::utils::street_names::discriminator;

/// Largest distance, in metres, between a combined address and its OSM address: the combined point
/// is on the door, farther the OSM address is to correct or confirm. A door placed by hand on the
/// imagery, in the property registry or in OSM, is often 1 or 2 m from the other one: within this
/// tolerance, chosen by us, both are on the same door.
pub(in crate::db::combined) const MAX_OSM_DISTANCE_M: f64 = 5.0;

/// Largest distance, in metres, between a RQA address combined on its RQA point, not moved by hand on its door
/// (see `move_rqa_address`), and its OSM address: the RQA points are not on the doors, unlike those of the property
/// registry units (5 m from them in half of the combined addresses of Les Îles-de-la-Madeleine, within 80 m in
/// 99 % of them, November 2026). Chosen by us, to limit the addresses to check: farther, the OSM address is to
/// correct.
pub(super) const MAX_UNMOVED_OSM_DISTANCE_M: f64 = 150.0;

/// Distance, in metres, from which the OSM address of a RQA address on its RQA point, not moved by hand, is to
/// check (a warning), within `MAX_UNMOVED_OSM_DISTANCE_M`. Chosen by us: 2 % of the combined addresses of Les
/// Îles-de-la-Madeleine have their RQA point farther from their door.
pub(super) const UNMOVED_OSM_WARNING_DISTANCE_M: f64 = 50.0;
/// Largest distance, in metres, of an OSM address on another section of the street (its OSM street has
/// another discriminator): farther, it is another address with the same civic number on another section
/// (e.g. a route through several former municipalities), not this address on the wrong section
pub(super) const MAX_OTHER_SECTION_DISTANCE_M: f64 = 200.0;
/// Whether the `addr:postcode` of the OSM addresses is checked (missing, or another postal code than the RQA ones).
/// The RQA postal codes can go in OSM: the MRNF acquired them from Canada Post with the right to redistribute
/// them, which Canada Post confirmed on the OSM forum, for Quebec only (see also `COPY_POSTCODES` in the frontend
/// `osmNodesToAdd.ts`).
pub(super) const CHECK_POSTCODES: bool = true;
/// Whether the units of the combined addresses are compared with the `addr:flats` of the OSM addresses (missing
/// units, or address without unit missing from the list): the units are not added to OSM, as decided with the OSM
/// community of Quebec, those of a residential tower being too many to list (see also `COPY_UNITS` in the frontend
/// `osmNodesToAdd.ts`). The `addr:flats` already in OSM are still read, to match the OSM addresses.
pub(super) const CHECK_UNITS: bool = false;
/// Largest edit distance between an `addr:city` and an accepted city name, compared without case, accents,
/// spaces and punctuation, for a typo of this name (e.g. `Cap-aux-Meiles`); farther, it is another city
const MAX_CITY_TYPO_DISTANCE: usize = 2;
/// Buffer, in metres, around the OSM buildings having an entrance: a combined address within it goes
/// on an entrance (in the iD editor), otherwise it is added as a node
const BUILDING_BUFFER_M: f64 = 2.0;

/// OSM address point (a node, or the center of a way or relation)
#[derive(Clone)]
pub(super) struct OsmAddress {
    pub(super) osm_id: String,
    /// `node`, `way` or `relation`
    pub(super) element_type: String,
    /// Tagged `entrance` or `routing:entrance`: the address on a door of the building
    pub(super) entrance: bool,
    /// One of the units of its `addr:flats` (see `element_units`)
    pub(super) unit: Option<String>,
    /// `addr:street`
    pub(super) street: String,
    /// `addr:postcode`
    pub(super) postcode: Option<String>,
    /// `addr:city`
    pub(super) city: Option<String>,
    /// `addr:suburb`
    pub(super) suburb: Option<String>,
    /// `addr:borough`
    pub(super) borough: Option<String>,
    pub(super) lon: f64,
    pub(super) lat: f64,
    /// Fingerprint of its row, without its row id and timestamps: any change of its tags or point changes it (see
    /// `ignored`)
    pub(super) version: String,
    /// Its `addr:street` and the name of the closest OSM street with this name in another case (`Chemin du Quai`
    /// and `Chemin du quai`), closer than those with exactly its `addr:street`, within
    /// `MAX_OTHER_SECTION_DISTANCE_M`: one of the two names is to correct in OSM. Its street is otherwise the
    /// one with exactly its `addr:street` farther, e.g. another section of the street.
    pub(super) street_in_other_case: Option<(String, String)>,
}

/// OSM addresses with a numeric housenumber and a street, by street key and civic number
pub(super) type OsmAddresses = HashMap<(String, i32), Vec<OsmAddress>>;

/// OSM addresses by the key of their street name, and by the key of this name without its
/// discriminator, to find an address on another section of a street in sections
pub(super) struct OsmIndex {
    pub(super) by_key: OsmAddresses,
    pub(super) by_base_key: OsmAddresses,
    /// By the key of their street name with spaces instead of hyphens (see `spaced_key`)
    pub(super) by_spaced_key: OsmAddresses,
    /// Those whose housenumber has a civic suffix of one letter (see `civic_and_suffix`), by street key, civic
    /// number and uppercase suffix: each one is a distinct address (see `separate_suffixes`)
    pub(super) by_suffix: HashMap<(String, i32, String), Vec<OsmAddress>>,
}

/// Street key with spaces instead of hyphens, to find the OSM elements of an address whose `addr:street` lacks the
/// hyphens of the street name (`Chemin de la Dune du Sud` for `Chemin de la Dune-du-Sud`), or has others
pub(super) fn spaced_key(key: &str) -> String {
    key.replace('-', " ")
}

/// Civic numbers of an OSM `addr:housenumber`, each with its civic suffix (see `civic_and_suffix`): one, or several
/// separated by semicolons on the node of the civic numbers sharing a point (`244;246`, `1062;1062A`, see
/// `mergeNodes` in the frontend), the values which are not civic numbers being left out
pub(super) fn civics_and_suffixes(housenumber: &str) -> Vec<(i32, Option<String>)> {
    housenumber
        .split(';')
        .filter_map(|value| civic_and_suffix(value.trim()))
        .collect()
}

/// Civic number of a value of an OSM `addr:housenumber`, with its civic suffix of one letter in uppercase when it has one,
/// right after the number or after a space (`1062`, `1062A`, `1062 a`); none for any other housenumber (a range, a
/// fraction, several numbers)
pub(super) fn civic_and_suffix(housenumber: &str) -> Option<(i32, Option<String>)> {
    let digits = housenumber.trim_end_matches(|c: char| !c.is_ascii_digit());
    let civic = digits.parse().ok()?;
    let rest = &housenumber[digits.len()..];
    let letter = rest.strip_prefix(' ').unwrap_or(rest);
    match letter.len() {
        0 if rest.is_empty() => Some((civic, None)),
        1 if letter.chars().all(|c| c.is_ascii_alphabetic()) => {
            Some((civic, Some(letter.to_ascii_uppercase())))
        }
        _ => None,
    }
}

/// SQL of the street name of the OSM address `address`: the name of the closest OSM street with its `addr:street`
/// as name, its `official_name` when present, which has the discriminator of a street in sections (as in
/// `osm_street_names_by_municipality_code`), else its `addr:street`
///
/// * `address` - Alias of the OSM addresses table
pub(in crate::db::combined) fn osm_street_name_sql(address: &str) -> String {
    format!(
        "COALESCE((SELECT COALESCE(NULLIF(s.official_name, ''), s.name) FROM {streets} s \
         WHERE s.municipality_code = {address}.municipality_code AND s.name = {address}.street \
         ORDER BY s.geog <-> {address}.geog LIMIT 1), {address}.street)",
        streets = get_full_osm_streets_table(),
    )
}

/// OSM addresses of the municipality with the civic numbers, by street key (of the OSM street name) and civic
/// number, those with a civic suffix of one letter apart (see `OsmIndex::by_suffix`)
///
/// * `code` - Municipality code
/// * `civics` - Civic numbers of the addresses to find in OSM
pub(super) async fn osm_addresses(code: i32, civics: &[i32]) -> Result<OsmIndex> {
    // The street of an address is the one of its closest OSM street (see `osm_street_name_sql`). The housenumber is
    // compared as text: a cast of the non numeric housenumbers would fail. With a letter, its number is compared (see `civic_and_suffix`); a list
    // (see `civics_and_suffixes`) is read whatever its civic numbers, the lists being few.
    let rows = sqlx::query(&format!(
        "SELECT a.osm_id, a.element_type, {street} AS street, a.housenumber, \
         (a.entrance IS NOT NULL OR a.routing_entrance IS NOT NULL) AS entrance, NULLIF(a.unit, '') AS unit, \
         NULLIF(a.postcode, '') AS postcode, NULLIF(a.city, '') AS city, NULLIF(a.suburb, '') AS suburb, \
         NULLIF(a.borough, '') AS borough, \
         ST_X(a.geog::geometry) AS lon, ST_Y(a.geog::geometry) AS lat, \
         {version} AS version, a.street AS addr_street, \
         (SELECT s.name FROM {streets} s WHERE s.municipality_code = a.municipality_code \
             AND lower(s.name) = lower(a.street) AND ST_DWithin(s.geog, a.geog, {MAX_OTHER_SECTION_DISTANCE_M}) \
             ORDER BY s.geog <-> a.geog LIMIT 1) AS closest_street_any_case \
         FROM {addresses} a \
         WHERE a.municipality_code = $1 AND a.street IS NOT NULL AND a.geog IS NOT NULL \
         AND (COALESCE(substring(a.housenumber from '^([0-9]+) ?[A-Za-z]$'), a.housenumber) \
             IN (SELECT unnest($2::int[])::text) OR a.housenumber LIKE '%;%')",
        street = osm_street_name_sql("a"),
        version = osm_version_sql("a"),
        addresses = get_full_osm_addresses_table(),
        streets = get_full_osm_streets_table(),
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Parsing a street name is costly: one key per distinct name, not per address
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut key_of = |name: &str| {
        keys.entry(name.to_string())
            .or_insert_with_key(|name| street_key(name, code))
            .clone()
    };
    let mut index = OsmIndex {
        by_key: OsmAddresses::new(),
        by_base_key: OsmAddresses::new(),
        by_spaced_key: OsmAddresses::new(),
        by_suffix: HashMap::new(),
    };
    for r in &rows {
        let address = || OsmAddress {
            osm_id: r.get("osm_id"),
            element_type: r.get("element_type"),
            entrance: r.get("entrance"),
            unit: r.get("unit"),
            street: r.get("addr_street"),
            postcode: r.get("postcode"),
            city: r.get("city"),
            suburb: r.get("suburb"),
            borough: r.get("borough"),
            lon: r.get("lon"),
            lat: r.get("lat"),
            version: r.get("version"),
            street_in_other_case: r
                .get::<Option<String>, _>("closest_street_any_case")
                .map(|closest| (r.get::<String, _>("addr_street"), closest))
                .filter(|(addr_street, closest)| addr_street != closest),
        };
        let street: String = r.get("street");
        let base = street.split(" (").next().unwrap_or(&street);
        for (civic, suffix) in civics_and_suffixes(&r.get::<String, _>("housenumber")) {
            if let Some(suffix) = suffix {
                let key = (key_of(&street), civic, suffix);
                index.by_suffix.entry(key).or_default().push(address());
                continue;
            }
            for (addresses, key) in [
                (&mut index.by_key, key_of(&street)),
                (&mut index.by_base_key, key_of(base)),
                (&mut index.by_spaced_key, spaced_key(&key_of(&street))),
            ] {
                addresses.entry((key, civic)).or_default().push(address());
            }
        }
    }
    Ok(index)
}

/// OSM address of a combined address, with its distance in metres
pub(super) type OsmDistance<'a> = (&'a OsmAddress, f64);

/// OSM address matched with a combined address, see `osm_match`
pub(super) enum OsmMatch<'a> {
    Found(OsmDistance<'a>),
    /// Several OSM points with the same address (and unit), none on an entrance: to correct in OSM
    Duplicates(Vec<OsmDistance<'a>>),
}

impl<'a> OsmMatch<'a> {
    /// The matched address, or the closest of the duplicates
    pub(super) fn closest(&self) -> OsmDistance<'a> {
        match self {
            OsmMatch::Found(found) => *found,
            OsmMatch::Duplicates(duplicates) => closest(duplicates.iter().copied()),
        }
    }
}

/// The address with its distance in metres to `(lon, lat)`
pub(super) fn with_distance(address: &OsmAddress, (lon, lat): (f64, f64)) -> OsmDistance<'_> {
    (address, distance_meters(lat, lon, address.lat, address.lon))
}

/// The address at the smallest distance; `addresses` is not empty
fn closest<'a>(addresses: impl Iterator<Item = OsmDistance<'a>>) -> OsmDistance<'a> {
    addresses
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .expect("at least one OSM address")
}

/// OSM address of a combined address at `point`, among those with its street key and civic number. The
/// addresses without unit come first, the combined address being the one of the building, its units
/// combined on it. An entrance with the address is kept and the other points ignored (a shop often has its
/// address both on its entrance and on a separate point of interest), the entrance without unit first, else the
/// one with the units of the building (`280` with `addr:flats=102;103;106` on the door); without entrance, several
/// points with the same unit are duplicates, otherwise the closest point is kept.
///
/// * `found` - OSM addresses with the same street key and civic number
/// * `point` - `(lon, lat)` of the combined address
pub(super) fn osm_match(
    found: Option<&Vec<OsmAddress>>,
    point: (f64, f64),
) -> Option<OsmMatch<'_>> {
    let found = found?;
    let without_unit: Vec<&OsmAddress> = found.iter().filter(|a| a.unit.is_none()).collect();
    let candidates = if without_unit.is_empty() {
        found.iter().collect()
    } else {
        without_unit
    };
    for addresses in [&candidates, &found.iter().collect()] {
        if addresses.iter().any(|address| address.entrance) {
            let entrances = addresses.iter().filter(|a| a.entrance);
            return Some(OsmMatch::Found(closest(
                entrances.map(|a| with_distance(a, point)),
            )));
        }
    }
    let mut by_unit: HashMap<Option<&str>, Vec<OsmDistance>> = HashMap::new();
    for address in &candidates {
        by_unit
            .entry(address.unit.as_deref())
            .or_default()
            .push(with_distance(address, point));
    }
    if let Some(duplicates) = by_unit.into_values().find(|same| same.len() > 1) {
        return Some(OsmMatch::Duplicates(duplicates));
    }
    Some(OsmMatch::Found(closest(
        candidates.into_iter().map(|a| with_distance(a, point)),
    )))
}

/// OSM addresses of an address with apartment numbers, among those with its street key and civic number, when other
/// addresses with apartment numbers have this civic number (see `merge_building_units`): those with one of its units,
/// and those without a unit of the other ones which are closer to it. An OSM address is the one of a single door,
/// even within `MAX_OSM_DISTANCE_M` of several.
///
/// * `found` - OSM addresses with the same street key and civic number
/// * `others` - Other property registry addresses with apartment numbers at this civic number
pub(super) fn own_osm_addresses(
    found: &[OsmAddress],
    address: &PrAddress,
    others: &[&PrAddress],
) -> Vec<OsmAddress> {
    found
        .iter()
        .filter(|osm| {
            let has_its_unit = |address: &PrAddress| {
                osm.unit
                    .as_ref()
                    .is_some_and(|unit| address.letter_units.contains(unit))
            };
            let (_, distance) = with_distance(osm, (address.lon, address.lat));
            // Among addresses at the same distance (units on the same point), the first one by `id_provinc`
            let is_closer = |other: &PrAddress| {
                with_distance(osm, (other.lon, other.lat))
                    .1
                    .total_cmp(&distance)
                    .then_with(|| other.id_provinc.cmp(&address.id_provinc))
                    .is_lt()
            };
            has_its_unit(address)
                || !others
                    .iter()
                    .any(|other| has_its_unit(other) || is_closer(other))
        })
        .cloned()
        .collect()
}

/// Units of a combined address missing in OSM: those none of the OSM addresses with its civic number on its street
/// has in its `addr:flats`, on one node per unit or in a list on a node (`1;2`, read as one address per unit, see
/// `address_records`)
///
/// * `units` - Units of the combined address
/// * `found` - OSM addresses with the same street key and civic number
pub(super) fn missing_osm_units<'a>(
    units: &'a [String],
    found: Option<&Vec<OsmAddress>>,
) -> Vec<&'a String> {
    let in_osm: HashSet<&String> = found
        .into_iter()
        .flatten()
        .filter_map(|osm| osm.unit.as_ref())
        .collect();
    units.iter().filter(|unit| !in_osm.contains(unit)).collect()
}

/// `addr:flats` of an OSM element with the address without unit added to its units: the empty first element of the
/// list (`;1;2`, read as an address without unit and one address per unit, see `address_records`)
///
/// * `osm_id` - OSM element
/// * `found` - OSM addresses with the same street key and civic number, one per unit of each element
pub(super) fn unit_list_with_address_without_unit(osm_id: &str, found: &[OsmAddress]) -> String {
    let mut units: Vec<String> = found
        .iter()
        .filter(|osm| osm.osm_id == osm_id)
        .filter_map(|osm| osm.unit.clone())
        .collect();
    sort_units(&mut units);
    format!(";{}", units.join(";"))
}

/// Whether an OSM address is the one accepted as it is by hand for its combined address (see
/// `AddressAction::ForceOsm`): the same OSM element, unchanged in OSM since
///
/// * `osm` - OSM address matched with the combined address
/// * `forced` - OSM address accepted as it is, with its version then
pub(super) fn is_forced(osm: &OsmAddress, forced: Option<&ForcedOsm>) -> bool {
    forced.is_some_and(|forced| forced.osm_id == osm.osm_id && forced.version == osm.version)
}

/// `addr:city` of an OSM address that is not an accepted city name of its combined address
#[derive(Debug, PartialEq)]
pub(super) struct OtherCity<'a> {
    /// `addr:city`
    pub(super) city: &'a str,
    /// The accepted name it is a typo of, none for another city
    pub(super) typo_of: Option<&'a str>,
}

/// Differences of the address tags of an OSM address with its combined address, see `osm_tag_differences`
#[derive(Debug, Default, PartialEq)]
pub(super) struct OsmTagDifferences<'a> {
    /// Address tags missing in OSM, besides `addr:housenumber` and `addr:street` with which the OSM address
    /// is matched
    pub(super) missing: Vec<&'static str>,
    /// `addr:postcode`, when it is not one of the postal codes of the combined address
    pub(super) other_postcode: Option<&'a str>,
    /// `addr:city`, when it is not one of the accepted city names of the combined address
    pub(super) other_city: Option<OtherCity<'a>>,
    /// `addr:suburb`, when it is not the former municipality of the combined address
    pub(super) other_suburb: Option<&'a str>,
    /// `addr:borough`, when it is not the borough of the combined address
    pub(super) other_borough: Option<&'a str>,
}

impl OsmTagDifferences<'_> {
    /// Whether the OSM address has the whole combined address
    pub(super) fn is_empty(&self) -> bool {
        self.missing.is_empty()
            && self.other_postcode.is_none()
            && self.other_city.is_none()
            && self.other_suburb.is_none()
            && self.other_borough.is_none()
    }
}

/// Differences of the address tags of an OSM address with its combined address: the OSM address must have its
/// city, and with `check_postcodes` its postal code, the postal code being one of those of the combined address
/// (the spaces and case are ignored) and the city one of its accepted names, else a typo of the closest one (see
/// `MAX_CITY_TYPO_DISTANCE`) or another city; without postal codes or accepted names, only the presence of
/// the tag is checked. The OSM address of an address in a former municipality must have its name in `addr:suburb`,
/// and the one of an address in a borough its name in `addr:borough`, which are not checked elsewhere.
///
/// * `osm` - OSM address matched with the combined address
/// * `postal_codes` - Postal codes of the combined address, with a space
/// * `cities` - Accepted city names of the combined address (see `osm_cities`)
/// * `suburb` - Former municipality of the combined address, none outside the former municipalities
/// * `borough` - Borough of the combined address, none outside the boroughs
/// * `check_postcodes` - Whether to check the postal code (see `CHECK_POSTCODES`)
pub(super) fn osm_tag_differences<'a>(
    osm: &'a OsmAddress,
    postal_codes: &[String],
    cities: &'a [String],
    suburb: Option<&str>,
    borough: Option<&str>,
    check_postcodes: bool,
) -> OsmTagDifferences<'a> {
    let missing = [
        ("addr:postcode", &osm.postcode, check_postcodes),
        ("addr:city", &osm.city, true),
        ("addr:suburb", &osm.suburb, suburb.is_some()),
        ("addr:borough", &osm.borough, borough.is_some()),
    ]
    .into_iter()
    .filter(|(_, value, is_checked)| value.is_none() && *is_checked)
    .map(|(tag, ..)| tag)
    .collect();
    let other_postcode = osm.postcode.as_deref().filter(|postcode| {
        check_postcodes
            && !postal_codes.is_empty()
            && !postal_codes.contains(&format_postal_code_with_space(postcode))
    });
    let other_city = osm
        .city
        .as_deref()
        .filter(|city| !cities.is_empty() && !cities.iter().any(|name| name == city))
        .map(|city| {
            let key = city_key(city);
            let typo_of = cities
                .iter()
                .map(|name| (name, strsim::levenshtein(&key, &city_key(name))))
                .min_by_key(|(_, distance)| *distance)
                .filter(|(_, distance)| *distance <= MAX_CITY_TYPO_DISTANCE)
                .map(|(name, _)| name.as_str());
            OtherCity { city, typo_of }
        });
    let other_suburb = osm
        .suburb
        .as_deref()
        .filter(|in_osm| suburb.is_some_and(|suburb| suburb != *in_osm));
    let other_borough = osm
        .borough
        .as_deref()
        .filter(|in_osm| borough.is_some_and(|borough| borough != *in_osm));
    OsmTagDifferences {
        missing,
        other_postcode,
        other_city,
        other_suburb,
        other_borough,
    }
}

/// City name without case, accents, spaces and punctuation, to find the typos
fn city_key(city: &str) -> String {
    normalize_latin_text(&city.to_lowercase())
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// Canada Post municipality names of postal codes, from the DGEQ postal codes (several for some codes)
///
/// * `postal_codes` - Postal codes, with a space
///
/// Returns the names by postal code, with a space, in alphabetical order.
pub(in crate::db::combined) async fn postal_city_names(
    postal_codes: &[&String],
) -> Result<HashMap<String, Vec<String>>> {
    let codes: Vec<String> = postal_codes
        .iter()
        .map(|code| code.replace(' ', ""))
        .collect();
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT postal_code, municipality_name_postal AS name FROM {} \
         WHERE postal_code IN (SELECT unnest($1::text[])) AND municipality_name_postal IS NOT NULL \
         ORDER BY postal_code, name",
        get_full_postal_codes_table()
    ))
    .bind(&codes)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for r in &rows {
        names
            .entry(format_postal_code_with_space(
                &r.get::<String, _>("postal_code"),
            ))
            .or_default()
            .push(r.get("name"));
    }
    Ok(names)
}

/// Canada Post municipality names of the postal codes of a combined address, each one once, in the order of its
/// postal codes
///
/// * `postal_codes` - Postal codes of the address, with a space
/// * `postal_names` - Canada Post municipality names by postal code (see `postal_city_names`)
pub(super) fn address_postal_names(
    postal_codes: &[String],
    postal_names: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in postal_codes
        .iter()
        .flat_map(|code| postal_names.get(code).into_iter().flatten())
    {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}

/// City names of a combined address: the name of its municipality, then its other Canada Post municipality names
/// (see `osm_cities` for those accepted in `addr:city`; all of them for an address in a former municipality)
///
/// * `municipality_name` - Name of the municipality of the address
/// * `postal_names` - Canada Post municipality names of the address (see `address_postal_names`)
pub(super) fn accepted_cities(municipality_name: &str, postal_names: &[String]) -> Vec<String> {
    let mut cities = vec![municipality_name.to_string()];
    cities.extend(
        postal_names
            .iter()
            .filter(|name| *name != municipality_name)
            .cloned(),
    );
    cities
}

/// City names accepted in the `addr:city` of the OSM address of a combined address. The first one is the
/// `addr:city` of an address added to OSM (`ville` of its feature): the discriminator of its street, which tells
/// apart the same civic number on the streets of the same name of a municipality, otherwise its Canada Post
/// municipality name when it has a single one, otherwise the name of its municipality. Then its other Canada Post
/// municipality names, which the addresses added to OSM before had, and, without discriminator, the name of its
/// municipality. A discriminator which is not one of its Canada Post names is to check by hand (see
/// `is_city_to_choose`). Not for an address in a former municipality, which has its own tag (`addr:suburb`): its
/// names are those of `accepted_cities`.
/// TODO: choose the `addr:city` of an address whose postal codes have several Canada Post municipality names (the
/// name of its municipality for now), from statistics of these postal codes.
///
/// * `street_name` - Corrected name of the combined street of the address, with its discriminator
/// * `municipality_name` - Name of the municipality of the address, empty when unknown
/// * `postal_names` - Canada Post municipality names of the address (see `address_postal_names`)
pub(super) fn osm_cities(
    street_name: Option<&str>,
    municipality_name: &str,
    postal_names: &[String],
) -> Vec<String> {
    let street_discriminator = street_name.and_then(discriminator);
    let city = match (street_discriminator, postal_names) {
        (Some(street_discriminator), _) => street_discriminator,
        (None, [postal_name]) => postal_name.as_str(),
        (None, _) => municipality_name,
    };
    let mut accepted = vec![city.to_string()];
    accepted.extend(postal_names.iter().filter(|name| *name != city).cloned());
    if street_discriminator.is_none() && !accepted.iter().any(|name| name == municipality_name) {
        accepted.push(municipality_name.to_string());
    }
    accepted.retain(|name| !name.is_empty());
    accepted
}

/// Whether the `addr:city` of a combined address is to choose by hand: the discriminator of its street is not one
/// of its Canada Post municipality names (e.g. `Route 199 (Havre-aux-Maisons)` at a postal code of
/// `Pointe-aux-Loups`). Either one can be its `addr:city`, or the discriminator or the postal code is to correct.
///
/// * `street_name` - Corrected name of the combined street of the address, with its discriminator
/// * `postal_names` - Canada Post municipality names of the address (see `address_postal_names`)
pub(super) fn is_city_to_choose(street_name: Option<&str>, postal_names: &[String]) -> bool {
    street_name
        .and_then(discriminator)
        .is_some_and(|discriminator| {
            !postal_names.is_empty() && !postal_names.iter().any(|name| name == discriminator)
        })
}

/// Whether each `(lon, lat)` point is within `BUILDING_BUFFER_M` of an OSM building having an entrance
///
/// * `points` - Points of the combined addresses not in OSM
pub(super) async fn in_buildings_with_entrance(points: &[(f64, f64)]) -> Result<Vec<bool>> {
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let (lons, lats): (Vec<f64>, Vec<f64>) = points.iter().copied().unzip();
    let inside: Vec<bool> = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {} b WHERE b.entrance_count > 0 \
         AND ST_DWithin(b.geog, ST_Point(p.lon, p.lat, 4326)::geography, $3)) \
         FROM unnest($1::float8[], $2::float8[]) WITH ORDINALITY AS p(lon, lat, index) \
         ORDER BY p.index",
        get_full_buildings_table()
    ))
    .bind(&lons)
    .bind(&lats)
    .bind(BUILDING_BUFFER_M)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(inside)
}

/// Name of the closest named OSM street of the municipality to each point, none without OSM street
///
/// Without any named OSM street of the municipality (not downloaded), the search is skipped: the nearest neighbour
/// search on the index of the streets would read the streets of every other municipality for each point.
///
/// * `code` - Municipality code
/// * `points` - (longitude, latitude) points
pub(super) async fn closest_street_names(
    code: i32,
    points: &[(f64, f64)],
) -> Result<Vec<Option<String>>> {
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let (lons, lats): (Vec<f64>, Vec<f64>) = points.iter().copied().unzip();
    let names: Vec<Option<String>> = sqlx::query_scalar(&format!(
        "SELECT CASE WHEN EXISTS (SELECT FROM {streets} WHERE municipality_code = $1 AND name IS NOT NULL) \
         THEN (SELECT s.name FROM {streets} s WHERE s.municipality_code = $1 AND s.name IS NOT NULL \
         ORDER BY s.geog <-> ST_Point(p.lon, p.lat, 4326)::geography LIMIT 1) END \
         FROM unnest($2::float8[], $3::float8[]) WITH ORDINALITY AS p(lon, lat, index) \
         ORDER BY p.index",
        streets = get_full_osm_streets_table()
    ))
    .bind(code)
    .bind(&lons)
    .bind(&lats)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_civics_and_suffixes() {
        // (housenumber, civic numbers and suffixes)
        let cases = [
            ("1062", vec![(1062, None)]),
            ("1062;1062A", vec![(1062, None), (1062, Some("A"))]),
            ("244; 246 ;248", vec![(244, None), (246, None), (248, None)]),
            ("244;;x;250", vec![(244, None), (250, None)]),
            ("244,246", vec![]),
            ("", vec![]),
        ];
        for (housenumber, expected) in cases {
            let expected: Vec<(i32, Option<String>)> = expected
                .into_iter()
                .map(|(civic, suffix): (i32, Option<&str>)| (civic, suffix.map(String::from)))
                .collect();
            assert_eq!(
                civics_and_suffixes(housenumber),
                expected,
                "{housenumber:?}"
            );
        }
    }

    #[test]
    fn test_spaced_key() {
        // Street names in OSM without the hyphens of the ones of the combined addresses, or with others
        let cases = [
            ("Chemin de la Dune du Sud", "Chemin de la Dune-du-Sud"),
            ("Chemin de la Grande Allée", "Chemin de la Grande-Allée"),
            ("chemin John Aucoin", "Chemin John-Aucoin"),
            ("Chemin du Gros-Cap", "Chemin du Gros Cap"),
        ];
        for (in_osm, combined) in cases {
            let key = |name: &str| spaced_key(&street_key(name, 1023));
            assert_eq!(key(in_osm), key(combined), "{in_osm}");
        }
        assert_ne!(
            spaced_key(&street_key("Chemin du Sud", 1023)),
            spaced_key(&street_key("Chemin de la Dune-du-Sud", 1023))
        );
    }

    #[test]
    fn test_civic_and_suffix() {
        // (housenumber, civic number and suffix)
        let cases = [
            ("1062", Some((1062, None))),
            ("1062A", Some((1062, Some("A")))),
            ("1062a", Some((1062, Some("A")))),
            ("1062 A", Some((1062, Some("A")))),
            ("1062 ", None),
            ("1062AB", None),
            ("1062½", None),
            ("1062 1/2", None),
            ("1062-1064", None),
            ("1062;1062A", None),
            ("A", None),
            ("", None),
        ];
        for (housenumber, expected) in cases {
            assert_eq!(
                civic_and_suffix(housenumber),
                expected.map(|(civic, suffix)| (civic, suffix.map(String::from))),
                "{housenumber:?}"
            );
        }
    }

    #[test]
    fn test_own_osm_addresses() {
        use super::super::pr::range_address;
        // One metre north, in degrees of latitude, with the Earth radius of `distance_meters`
        const METER: f64 = 1.0 / 111_195.0;
        let door = |id_provinc: &str, unit: &str, north: f64| {
            let mut address = range_address(7, 7);
            address.id_provinc = id_provinc.to_string();
            address.letter_units = vec![unit.to_string()];
            (address.lon, address.lat) = (-73.0, 45.0 + north * METER);
            address
        };
        let osm = |osm_id: &str, unit: Option<&str>, north: f64| OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            entrance: true,
            unit: unit.map(str::to_string),
            street: String::new(),
            postcode: None,
            city: None,
            suburb: None,
            borough: None,
            lon: -73.0,
            lat: 45.0 + north * METER,
            version: String::new(),
            street_in_other_case: None,
        };
        // (description, OSM addresses, points of the doors of the units 1 and 2, ids of the OSM addresses of each)
        let cases = [
            (
                "each one on its door, 4 m apart",
                vec![osm("a", None, 0.0), osm("b", None, 4.0)],
                [0.0, 4.0],
                [vec!["a"], vec!["b"]],
            ),
            (
                "a single one, on its closest door only",
                vec![osm("a", None, 3.0)],
                [0.0, 4.0],
                [vec![], vec!["a"]],
            ),
            (
                "with the unit of the farther door",
                vec![osm("a", Some("1"), 4.0)],
                [0.0, 4.0],
                [vec!["a"], vec![]],
            ),
            (
                "doors on the same point: on the first one",
                vec![osm("a", None, 0.0)],
                [0.0, 0.0],
                [vec!["a"], vec![]],
            ),
            ("without OSM address", vec![], [0.0, 4.0], [vec![], vec![]]),
        ];
        for (description, found, [north_1, north_2], expected) in cases {
            let doors = [door("1", "1", north_1), door("2", "2", north_2)];
            let ids = |address: &PrAddress, other: &PrAddress| -> Vec<String> {
                own_osm_addresses(&found, address, &[other])
                    .into_iter()
                    .map(|osm| osm.osm_id)
                    .collect()
            };
            assert_eq!(
                [ids(&doors[0], &doors[1]), ids(&doors[1], &doors[0])],
                expected.map(|ids| ids.into_iter().map(String::from).collect::<Vec<_>>()),
                "{description}"
            );
        }
    }

    #[test]
    fn test_osm_match() {
        let address = |osm_id: &str, lon: f64, entrance: bool, unit: Option<&str>| OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            entrance,
            unit: unit.map(str::to_string),
            street: String::new(),
            postcode: None,
            city: None,
            suburb: None,
            borough: None,
            lon,
            lat: 47.0,
            version: String::new(),
            street_in_other_case: None,
        };
        let cases = [
            (
                "one point",
                vec![address("node/1", -61.0001, false, None)],
                "node/1 8",
            ),
            (
                // A point of interest closer than the entrance with the same address
                "entrance and point of interest",
                vec![
                    address("node/2", -61.00001, false, None),
                    address("node/3", -61.0002, true, None),
                ],
                "node/3 15",
            ),
            (
                // The entrance has the units of the building: the points without unit are points of interest
                "entrance with units and points of interest",
                vec![
                    address("node/11", -61.00001, false, None),
                    address("way/12", -61.0003, false, None),
                    address("node/13", -61.0002, true, Some("102")),
                    address("node/13", -61.0002, true, Some("103")),
                ],
                "node/13 15",
            ),
            (
                // The entrance without unit comes before the one of a unit
                "entrance without unit and entrance of a unit",
                vec![
                    address("node/14", -61.0002, true, None),
                    address("node/15", -61.00001, true, Some("1")),
                ],
                "node/14 15",
            ),
            (
                "duplicates without entrance",
                vec![
                    address("node/4", -61.0001, false, None),
                    address("way/5", -61.0002, false, None),
                ],
                "duplicates node/4 way/5",
            ),
            (
                // The units of the building are not duplicates of its address
                "address and its units",
                vec![
                    address("node/6", -61.0002, false, None),
                    address("node/7", -61.00001, false, Some("1")),
                    address("node/8", -61.00001, false, Some("2")),
                ],
                "node/6 15",
            ),
            (
                "only units, two with the same unit",
                vec![
                    address("node/9", -61.0001, false, Some("1")),
                    address("node/10", -61.0002, false, Some("1")),
                ],
                "duplicates node/9 node/10",
            ),
        ];
        for (label, addresses, expected) in cases {
            let found = match osm_match(Some(&addresses), (-61.0, 47.0)).unwrap() {
                OsmMatch::Found((address, distance)) => {
                    format!("{} {}", address.osm_id, distance.round())
                }
                OsmMatch::Duplicates(duplicates) => {
                    let ids: Vec<&str> =
                        duplicates.iter().map(|(a, _)| a.osm_id.as_str()).collect();
                    format!("duplicates {}", ids.join(" "))
                }
            };
            assert_eq!(found, expected, "{label}");
        }
        assert!(osm_match(None, (-61.0, 47.0)).is_none());
    }

    #[test]
    fn test_osm_tag_differences() {
        let codes = ["G4T 6A8".to_string(), "G4T 6A9".to_string()];
        let city = Some("Grosse-Île");
        // (case, addr:postcode, addr:city, with the combined postal codes, missing tags, other postcode)
        let cases = [
            ("complete", Some("G4T 6A8"), city, true, vec![], None),
            (
                "without space, lowercase",
                Some("g4t6a9"),
                city,
                true,
                vec![],
                None,
            ),
            (
                "other postal code",
                Some("G4T 6B5"),
                city,
                true,
                vec![],
                Some("G4T 6B5"),
            ),
            (
                "missing tags",
                None,
                None,
                true,
                vec!["addr:postcode", "addr:city"],
                None,
            ),
            (
                "no combined postal code",
                Some("G4T 6B5"),
                city,
                false,
                vec![],
                None,
            ),
            (
                "no combined postal code, missing",
                None,
                city,
                false,
                vec!["addr:postcode"],
                None,
            ),
        ];
        for (label, postcode, city, with_codes, missing, other_postcode) in cases {
            let check_postcodes = true;
            let osm = OsmAddress {
                osm_id: "node/1".to_string(),
                element_type: "node".to_string(),
                entrance: false,
                unit: None,
                street: String::new(),
                postcode: postcode.map(str::to_string),
                city: city.map(str::to_string),
                suburb: None,
                borough: None,
                lon: -61.0,
                lat: 47.0,
                version: String::new(),
                street_in_other_case: None,
            };
            let postal_codes = if with_codes { &codes[..] } else { &[] };
            assert_eq!(
                osm_tag_differences(&osm, postal_codes, &[], None, None, check_postcodes),
                OsmTagDifferences {
                    missing,
                    other_postcode,
                    other_city: None,
                    other_suburb: None,
                    other_borough: None,
                },
                "{label}"
            );
        }
    }

    #[test]
    fn test_missing_osm_units() {
        let address = |unit: Option<&str>| OsmAddress {
            osm_id: "node/1".to_string(),
            element_type: "node".to_string(),
            entrance: false,
            unit: unit.map(str::to_string),
            street: String::new(),
            postcode: None,
            city: None,
            suburb: None,
            borough: None,
            lon: -61.0,
            lat: 47.0,
            version: String::new(),
            street_in_other_case: None,
        };
        // (case, units of the combined address, `addr:flats` of each OSM address, none without OSM address; expected)
        type Osm<'a> = Option<Vec<Option<&'a str>>>;
        let cases: Vec<(&str, Vec<&str>, Osm, Vec<&str>)> = vec![
            ("without units", vec![], Some(vec![None]), vec![]),
            (
                "OSM address without unit",
                vec!["1", "2"],
                Some(vec![None]),
                vec!["1", "2"],
            ),
            (
                "one OSM address per unit",
                vec!["1", "2"],
                Some(vec![Some("1"), Some("2")]),
                vec![],
            ),
            (
                "a unit missing in OSM",
                vec!["1", "2", "3"],
                Some(vec![None, Some("3"), Some("1")]),
                vec!["2"],
            ),
            (
                "another unit in OSM",
                vec!["1"],
                Some(vec![Some("1"), Some("A")]),
                vec![],
            ),
            ("without OSM address", vec!["1"], None, vec!["1"]),
        ];
        for (label, units, osm, expected) in cases {
            let units: Vec<String> = units.into_iter().map(String::from).collect();
            let found: Option<Vec<OsmAddress>> =
                osm.map(|units| units.into_iter().map(address).collect());
            assert_eq!(
                missing_osm_units(&units, found.as_ref()),
                expected.iter().collect::<Vec<_>>(),
                "{label}"
            );
        }
    }

    #[test]
    fn test_unit_list_with_address_without_unit() {
        let address = |osm_id: &str, unit: Option<&str>| OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            entrance: false,
            unit: unit.map(str::to_string),
            street: String::new(),
            postcode: None,
            city: None,
            suburb: None,
            borough: None,
            lon: -61.0,
            lat: 47.0,
            version: String::new(),
            street_in_other_case: None,
        };
        // (case, (OSM element, `addr:flats`) of each OSM address; expected for node/1)
        type Osm<'a> = Vec<(&'a str, Option<&'a str>)>;
        let cases: Vec<(&str, Osm, &str)> = vec![
            ("one unit", vec![("node/1", Some("1"))], ";1"),
            (
                "list of units, in order",
                vec![
                    ("node/1", Some("10")),
                    ("node/1", Some("A")),
                    ("node/1", Some("2")),
                ],
                ";2;10;A",
            ),
            (
                "units of another element",
                vec![("node/1", Some("1")), ("node/2", Some("2"))],
                ";1",
            ),
        ];
        for (label, osm, expected) in cases {
            let found: Vec<OsmAddress> = osm
                .into_iter()
                .map(|(id, unit)| address(id, unit))
                .collect();
            assert_eq!(
                unit_list_with_address_without_unit("node/1", &found),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_is_forced() {
        let osm = OsmAddress {
            osm_id: "node/1".to_string(),
            element_type: "node".to_string(),
            entrance: false,
            unit: None,
            street: String::new(),
            postcode: None,
            city: Some("Fatima".to_string()),
            suburb: None,
            borough: None,
            lon: -61.0,
            lat: 47.0,
            version: "v1".to_string(),
            street_in_other_case: None,
        };
        // (case, id and version of the OSM address accepted as it is, expected)
        let cases = [
            ("none accepted", None, false),
            ("same element, unchanged", Some(("node/1", "v1")), true),
            (
                "same element, changed in OSM",
                Some(("node/1", "v0")),
                false,
            ),
            ("other element", Some(("node/2", "v1")), false),
        ];
        for (label, forced, expected) in cases {
            let forced = forced.map(|(osm_id, version)| ForcedOsm {
                osm_id: osm_id.to_string(),
                version: version.to_string(),
            });
            assert_eq!(is_forced(&osm, forced.as_ref()), expected, "{label}");
        }
    }

    #[test]
    fn test_osm_city_differences() {
        let cities = [
            "Les Îles-de-la-Madeleine".to_string(),
            "Cap-aux-Meules".to_string(),
        ];
        // (case, addr:city, accepted names, expected typo of an accepted name or another city)
        let cases = [
            (
                "municipality name",
                "Les Îles-de-la-Madeleine",
                &cities[..],
                None,
            ),
            ("postal name", "Cap-aux-Meules", &cities, None),
            (
                "typo",
                "Cap-aux-Meiles",
                &cities,
                Some(Some("Cap-aux-Meules")),
            ),
            (
                "hyphen",
                "Les-Îles-de-la-Madeleine",
                &cities,
                Some(Some("Les Îles-de-la-Madeleine")),
            ),
            (
                "case, spaces",
                "cap aux meules",
                &cities,
                Some(Some("Cap-aux-Meules")),
            ),
            ("other city", "Fatima", &cities, Some(None)),
            ("no accepted name", "Fatima", &[], None),
        ];
        for (label, city, accepted, expected) in cases {
            let osm = OsmAddress {
                osm_id: "node/1".to_string(),
                element_type: "node".to_string(),
                entrance: false,
                unit: None,
                street: String::new(),
                postcode: Some("G4T 1A1".to_string()),
                city: Some(city.to_string()),
                suburb: None,
                borough: None,
                lon: -61.0,
                lat: 47.0,
                version: String::new(),
                street_in_other_case: None,
            };
            assert_eq!(
                osm_tag_differences(&osm, &[], accepted, None, None, true).other_city,
                expected.map(|typo_of| OtherCity { city, typo_of }),
                "{label}"
            );
        }
    }

    #[test]
    fn test_address_postal_names() {
        let postal_names = HashMap::from([
            ("G4T 1A1".to_string(), vec!["Cap-aux-Meules".to_string()]),
            (
                "G4T 1A2".to_string(),
                vec!["Cap-aux-Meules".to_string(), "Fatima".to_string()],
            ),
        ]);
        let codes = |list: &[&str]| list.iter().map(|code| code.to_string()).collect::<Vec<_>>();
        // (case, postal codes of the address, expected names)
        let cases = [
            ("no postal code", codes(&[]), vec![]),
            ("unknown postal code", codes(&["G4T 9Z9"]), vec![]),
            ("one name", codes(&["G4T 1A1"]), vec!["Cap-aux-Meules"]),
            (
                "names of several codes, once each",
                codes(&["G4T 1A1", "G4T 1A2"]),
                vec!["Cap-aux-Meules", "Fatima"],
            ),
        ];
        for (label, postal_codes, expected) in cases {
            assert_eq!(
                address_postal_names(&postal_codes, &postal_names),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_accepted_cities() {
        // (case, Canada Post names of the address, expected)
        let cases = [
            ("no Canada Post name", vec![], vec!["Laval"]),
            (
                "Canada Post names after the municipality name",
                vec!["Sainte-Rose", "Vimont"],
                vec!["Laval", "Sainte-Rose", "Vimont"],
            ),
            (
                "Canada Post name which is the municipality name, once",
                vec!["Vimont", "Laval"],
                vec!["Laval", "Vimont"],
            ),
        ];
        for (label, postal_names, expected) in cases {
            let postal_names: Vec<String> = postal_names.into_iter().map(str::to_string).collect();
            assert_eq!(accepted_cities("Laval", &postal_names), expected, "{label}");
        }
    }

    #[test]
    fn test_osm_cities() {
        // (case, street name, municipality name, Canada Post names of the address, expected names accepted in
        // `addr:city`)
        let cases = [
            ("no name", Some("Chemin Principal"), "", vec![], vec![]),
            (
                "municipality name only",
                Some("Chemin Principal"),
                "L'Île-d'Anticosti",
                vec![],
                vec!["L'Île-d'Anticosti"],
            ),
            (
                "without street, single Canada Post name first",
                None,
                "L'Île-d'Anticosti",
                vec!["Port-Menier"],
                vec!["Port-Menier", "L'Île-d'Anticosti"],
            ),
            (
                "street without discriminator, single Canada Post name first",
                Some("Rue Principale"),
                "Laval",
                vec!["Sainte-Rose"],
                vec!["Sainte-Rose", "Laval"],
            ),
            (
                "street without discriminator, single Canada Post name which is the municipality name, once",
                Some("Rue Principale"),
                "Laval",
                vec!["Laval"],
                vec!["Laval"],
            ),
            (
                "street without discriminator, several Canada Post names after the municipality name",
                Some("Chemin du Marconi"),
                "Les Îles-de-la-Madeleine",
                vec!["Cap-aux-Meules", "Fatima"],
                vec!["Les Îles-de-la-Madeleine", "Cap-aux-Meules", "Fatima"],
            ),
            (
                "street without discriminator, several Canada Post names, one of them the municipality name",
                Some("Rue Principale"),
                "Laval",
                vec!["Laval", "Sainte-Rose"],
                vec!["Laval", "Sainte-Rose"],
            ),
            (
                "discriminator first, without the municipality name",
                Some("Route 199 (Havre-aux-Maisons)"),
                "Les Îles-de-la-Madeleine",
                vec!["Pointe-aux-Loups"],
                vec!["Havre-aux-Maisons", "Pointe-aux-Loups"],
            ),
            (
                "discriminator which is the Canada Post name, once",
                Some("Chemin Lapierre (Fatima)"),
                "Les Îles-de-la-Madeleine",
                vec!["Fatima"],
                vec!["Fatima"],
            ),
        ];
        for (label, street_name, municipality_name, postal_names, expected) in cases {
            let postal_names: Vec<String> = postal_names.into_iter().map(str::to_string).collect();
            assert_eq!(
                osm_cities(street_name, municipality_name, &postal_names),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_is_city_to_choose() {
        // (case, street name, Canada Post names of the address, expected)
        let cases = [
            (
                "discriminator which is a Canada Post name",
                Some("Chemin Lapierre (Fatima)"),
                vec!["Fatima"],
                false,
            ),
            (
                "discriminator which is not a Canada Post name",
                Some("Route 199 (Havre-aux-Maisons)"),
                vec!["Pointe-aux-Loups"],
                true,
            ),
            (
                "discriminator among several Canada Post names",
                Some("Route 199 (Havre-aux-Maisons)"),
                vec!["Havre-aux-Maisons", "Pointe-aux-Loups"],
                false,
            ),
            (
                "discriminator without Canada Post name",
                Some("Route 199 (Havre-aux-Maisons)"),
                vec![],
                false,
            ),
            (
                "street without discriminator",
                Some("Rue Principale"),
                vec!["Sainte-Rose"],
                false,
            ),
            ("without street", None, vec!["Sainte-Rose"], false),
        ];
        for (label, street_name, postal_names, expected) in cases {
            let postal_names: Vec<String> = postal_names.into_iter().map(str::to_string).collect();
            assert_eq!(
                is_city_to_choose(street_name, &postal_names),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_osm_tag_differences_suburb_and_borough() {
        // (case, former municipality of the combined address, addr:suburb, missing tags, other suburb), the same for
        // its borough and addr:borough
        let cases = [
            ("no former municipality", None, None, vec![], None),
            (
                "no former municipality, with addr:suburb",
                None,
                Some("Chomedey"),
                vec![],
                None,
            ),
            ("missing", Some("Chomedey"), None, vec!["addr:suburb"], None),
            ("same", Some("Chomedey"), Some("Chomedey"), vec![], None),
            (
                "other former municipality",
                Some("Chomedey"),
                Some("Pont-Viau"),
                vec![],
                Some("Pont-Viau"),
            ),
        ];
        for (label, suburb, in_osm, missing, other_suburb) in cases {
            let osm = OsmAddress {
                osm_id: "node/1".to_string(),
                element_type: "node".to_string(),
                entrance: false,
                unit: None,
                street: String::new(),
                postcode: Some("H7W 1A1".to_string()),
                city: Some("Laval".to_string()),
                suburb: in_osm.map(str::to_string),
                borough: None,
                lon: -73.7,
                lat: 45.5,
                version: String::new(),
                street_in_other_case: None,
            };
            let with_borough = OsmAddress {
                suburb: None,
                borough: osm.suburb.clone(),
                ..osm.clone()
            };
            assert_eq!(
                osm_tag_differences(&with_borough, &[], &[], None, suburb, true),
                OsmTagDifferences {
                    missing: missing.iter().map(|_| "addr:borough").collect(),
                    other_postcode: None,
                    other_city: None,
                    other_suburb: None,
                    other_borough: other_suburb,
                },
                "borough: {label}"
            );
            assert_eq!(
                osm_tag_differences(&osm, &[], &[], suburb, None, true),
                OsmTagDifferences {
                    missing,
                    other_postcode: None,
                    other_city: None,
                    other_suburb,
                    other_borough: None,
                },
                "{label}"
            );
        }
    }

    #[test]
    fn test_osm_tag_differences_without_postcodes() {
        let codes = ["G4T 6A8".to_string()];
        // (case, addr:postcode, addr:city, expected missing tags): the postal code is neither missing nor another one
        let cases = [
            (
                "other postal code",
                Some("G4T 6B5"),
                Some("Grosse-Île"),
                vec![],
            ),
            ("missing postal code", None, Some("Grosse-Île"), vec![]),
            ("missing city", None, None, vec!["addr:city"]),
        ];
        for (label, postcode, city, missing) in cases {
            let osm = OsmAddress {
                osm_id: "node/1".to_string(),
                element_type: "node".to_string(),
                entrance: false,
                unit: None,
                street: String::new(),
                postcode: postcode.map(str::to_string),
                city: city.map(str::to_string),
                suburb: None,
                borough: None,
                lon: -61.0,
                lat: 47.0,
                version: String::new(),
                street_in_other_case: None,
            };
            assert_eq!(
                osm_tag_differences(&osm, &codes, &[], None, None, false),
                OsmTagDifferences {
                    missing,
                    other_postcode: None,
                    other_city: None,
                    other_suburb: None,
                    other_borough: None,
                },
                "{label}"
            );
        }
    }
}
