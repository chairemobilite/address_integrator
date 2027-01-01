//! Property registry addresses of the map, with their street keys

use super::*;
use crate::db::end_dates::is_ended_sql;

/// Civic letter of the last civic number of a civic number range
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::db::combined) enum EndLetter {
    /// Unit number (592-2)
    Unit(u32),
    /// Uppercase civic suffix of one letter (135B)
    Suffix(char),
}

/// Civic number range of a property registry address (e.g. 7 à 19)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::db::combined) struct CivicRange {
    pub(in crate::db::combined) start: i32,
    pub(in crate::db::combined) end: i32,
    /// Without civic letters nor unit: its civic numbers are simple addresses (see `expand_ranges`)
    pub(in crate::db::combined) plain: bool,
    /// With a civic letter at its start or its end, each one a unit number or a civic suffix of one letter, and
    /// without apartment number (1749-1 à 1753, 133A à 135, 590 à 592-2): the letter is the one of its first or
    /// last civic number only, and the range is expanded like a plain one (see `expand_ranges`)
    pub(in crate::db::combined) lettered: bool,
    /// Civic letter of its last civic number, in a lettered range
    pub(in crate::db::combined) end_letter: Option<EndLetter>,
}

impl CivicRange {
    /// Civic numbers of the range with the parity of its start: the even and odd civic numbers are on each side of
    /// the street, in distinct ranges, in almost every case. A range with even and odd addresses on the same side is
    /// to fix by hand.
    pub(in crate::db::combined) fn civics(&self) -> impl Iterator<Item = i32> {
        (self.start..=self.end).step_by(2)
    }
}

/// Physical link of the building of a property registry unit with the ones beside it (`code_lien_physique`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PhysicalLink {
    /// `Détaché`
    Detached,
    /// `Jumelé`, or `En rangée` on one side or more
    Attached,
    /// `Intégré`: in a building with other units, e.g. a condominium of a tower
    Integrated,
}

impl PhysicalLink {
    /// Physical link of a `code_lien_physique` of the property registry (see its lookup table), none for another code
    fn from_code(code: i16) -> Option<Self> {
        match code {
            1 => Some(Self::Detached),
            2..=4 => Some(Self::Attached),
            5 => Some(Self::Integrated),
            _ => None,
        }
    }
}

/// The point of a unit is only approximate (`geog_approximate`), e.g. placed by hand without visible door
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::db::combined) struct Approximation {
    /// Largest distance to the right point, in metres, None when unknown
    pub(super) max_error_m: Option<i32>,
}

/// Property registry address of a unit, on one of the full street names of the unit
#[derive(Clone)]
pub(in crate::db::combined) struct PrAddress {
    pub(in crate::db::combined) id_provinc: String,
    pub(in crate::db::combined) street_name: String,
    pub(in crate::db::combined) civic: i32,
    pub(in crate::db::combined) simple: bool,
    /// Units in the numeric civic letters (see `pr_letter_units`), or apartment numbers of the units of its building
    /// (see `merge_building_units`)
    pub(in crate::db::combined) letter_units: Vec<String>,
    /// Apartment number, without leading zeros as in the RQA (0004 is unit 4). It does not make another address: the
    /// units of an address are those of the RQA, the property registry often having none.
    pub(super) apartment: Option<String>,
    /// Other units of its building with the same address, merged with it (see `merge_building_units`)
    pub(in crate::db::combined) other_units: Vec<OtherUnit>,
    pub(super) physical_link: Option<PhysicalLink>,
    /// Whether it is the address of a door, with the apartment numbers behind it, another door of its civic number
    /// being another address (see `merge_building_units`)
    pub(super) is_door: bool,
    /// Whether its units, merged in one address, can have distinct doors, to check by hand (see
    /// `merge_building_units`)
    pub(super) doors_to_check: bool,
    /// Civic letter which is not a unit (e.g. A)
    suffix: Option<String>,
    /// The unit has dwellings (`building_flats`)
    pub(super) has_flats: bool,
    pub(in crate::db::combined) lon: f64,
    pub(in crate::db::combined) lat: f64,
    /// Whether the point of the unit is on its entrance (`geog_changed_entrance_aligned`), e.g. moved by hand on its
    /// door in the reference property registry (see `move_pr_address`)
    pub(super) entrance_aligned: bool,
    /// None when its point is not approximate
    pub(super) approximation: Option<Approximation>,
    pub(super) in_bounds: bool,
    /// Civic number range of the address, kept on each of its civic numbers (see `expand_ranges`)
    pub(in crate::db::combined) range: Option<CivicRange>,
    /// Civic numbers of its range that are the civic number of another unit on the same street (e.g. 471 of a
    /// neighbouring lot in 469 à 473): not expanded
    other_unit_civics: Vec<i32>,
    /// Id of the RQA address accepted without property registry address (see `AddressAction::AcceptWithoutPr`),
    /// in place of a property registry address at its RQA point; none for a property registry address
    pub(super) rqa_id: Option<String>,
    /// Whether the point is the one moved by hand on the door of the RQA address (see `move_rqa_address`)
    pub(super) moved: bool,
    /// Whether the point, the one of a unit of the address, is not on its door yet (see `closest_unit_point`)
    pub(super) to_place: bool,
    /// Whether one of its units has addresses on several streets (see `set_on_several_streets`)
    pub(super) on_several_streets: bool,
}

/// Unit of a building merged with another one with the same address
#[derive(Debug, Clone)]
pub(in crate::db::combined) struct OtherUnit {
    pub(super) id_provinc: String,
    /// Longitude and latitude
    pub(super) point: (f64, f64),
    /// Whether its point is on its door (see `is_on_door`)
    pub(super) on_door: bool,
    /// See `PrAddress::approximation`
    pub(super) approximation: Option<Approximation>,
}

impl PrAddress {
    /// Address of a RQA address accepted without property registry address (see `rqa_id`), combined like a simple
    /// property registry address at its RQA point, or at the point moved by hand on its door, on its RQA street
    /// name. With a civic suffix of one letter (see `letter_suffix`), it is a distinct address (1B), whatever the
    /// other RQA addresses at its civic number.
    pub(super) fn from_rqa(
        id: &str,
        civic: i32,
        suffix: Option<&str>,
        street_name: &str,
        rqa_point: (f64, f64),
        moved: Option<(f64, f64)>,
    ) -> Self {
        let (lon, lat) = moved.unwrap_or(rqa_point);
        PrAddress {
            id_provinc: String::new(),
            street_name: street_name.to_string(),
            civic,
            simple: true,
            letter_units: vec![],
            apartment: None,
            other_units: vec![],
            physical_link: None,
            is_door: false,
            doors_to_check: false,
            suffix: suffix.map(String::from),
            // Unknown without property registry unit: not shown as an address without dwellings
            has_flats: true,
            lon,
            lat,
            entrance_aligned: false,
            approximation: None,
            in_bounds: true,
            range: None,
            other_unit_civics: vec![],
            rqa_id: Some(id.to_string()),
            moved: moved.is_some(),
            to_place: false,
            on_several_streets: false,
        }
    }

    /// Uppercase civic suffix which makes it a distinct address: the one of a RQA address accepted without
    /// property registry address (see `from_rqa`), or the one of a property registry address with a civic suffix
    /// of one letter (see `suffix_address_letters`)
    pub(super) fn distinct_suffix(&self) -> Option<&str> {
        self.suffix
            .as_deref()
            .filter(|_| self.rqa_id.is_some() || self.simple)
    }

    /// Whether it is a property registry address with a civic suffix which makes it a distinct address (see
    /// `distinct_suffix`), not a RQA address accepted without property registry address
    pub(super) fn is_pr_suffix_address(&self) -> bool {
        self.rqa_id.is_none() && self.distinct_suffix().is_some()
    }

    /// `id_provinc` of its unit, then those of the units merged with it (see `merge_building_units`)
    pub(in crate::db::combined) fn unit_ids(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.id_provinc.as_str())
            .chain(self.other_units.iter().map(|unit| unit.id_provinc.as_str()))
    }

    /// Range of a civic number of an expanded range (see `expand_ranges`), none for another address
    pub(super) fn expanded_range(&self) -> Option<CivicRange> {
        self.range.filter(|_| self.simple)
    }
}

/// (Matricule, civic number, uppercase civic suffix) of the property registry addresses with a civic suffix which
/// makes a distinct address (see `PrAddress::is_pr_suffix_address`): the RQA address of their matricule with this
/// suffix is a distinct address too (see `rqa_addresses`)
pub(in crate::db::combined) fn pr_suffix_addresses(
    addresses: &[PrAddress],
) -> HashSet<(String, i32, String)> {
    addresses
        .iter()
        .filter(|address| address.is_pr_suffix_address())
        .filter_map(|address| {
            Some((
                pr_matricule(&address.id_provinc).to_string(),
                address.civic,
                address.distinct_suffix()?.to_ascii_uppercase(),
            ))
        })
        .collect()
}

/// Property registry address of a plain civic number range, for tests
#[cfg(test)]
pub(super) fn range_address(start: i32, end: i32) -> PrAddress {
    PrAddress {
        id_provinc: String::new(),
        street_name: String::new(),
        civic: start,
        simple: false,
        letter_units: vec![],
        apartment: None,
        other_units: vec![],
        physical_link: None,
        is_door: false,
        doors_to_check: false,
        suffix: None,
        has_flats: false,
        lon: 0.0,
        lat: 0.0,
        entrance_aligned: false,
        approximation: None,
        in_bounds: true,
        range: Some(CivicRange {
            start,
            end,
            plain: true,
            lettered: false,
            end_letter: None,
        }),
        other_unit_civics: vec![],
        rqa_id: None,
        moved: false,
        to_place: false,
        on_several_streets: false,
    }
}

/// Area of the property registry addresses to get
#[derive(Clone, Copy)]
pub(in crate::db::combined) enum Area {
    /// West, south, east, north, and the only municipality to read there, None for all of them
    Bounds([f64; 4], Option<i32>),
    /// Municipality code
    Municipality(i32),
}

/// Maximum number of units of a property registry range of numeric civic letters, beyond which it is not
/// taken as units
const MAX_LETTER_UNITS: u32 = 100;

/// Largest difference between the end and the start civic numbers of a property registry range expanded in its civic
/// numbers (see `expand_ranges`): longer ranges are rare and span whole roads, most of their civic numbers not being
/// addresses
const MAX_RANGE_LENGTH: i32 = 200;

/// Whether a range is expanded in its civic numbers (see `expand_ranges`): plain or lettered, and not longer than
/// `MAX_RANGE_LENGTH`
fn expandable(range: &CivicRange) -> bool {
    (range.plain || range.lettered) && range.end - range.start <= MAX_RANGE_LENGTH
}

/// Property registry addresses with each plain or lettered civic number range (see `CivicRange::plain` and
/// `CivicRange::lettered`) not longer than `MAX_RANGE_LENGTH` replaced by a simple address on each of its civic
/// numbers (see `CivicRange::civics`), except those of other units (see `PrAddress::other_unit_civics`), at the point
/// of the unit, keeping the range: each one is then matched as a simple address. The civic letter of the start of a
/// lettered range (the unit or the civic suffix of the address) stays on its first civic number only, the one of
/// its end goes on its last civic number.
pub(super) fn expand_ranges(addresses: Vec<PrAddress>) -> Vec<PrAddress> {
    addresses
        .into_iter()
        .flat_map(|address| match address.range {
            Some(range) if expandable(&range) => range
                .civics()
                .filter(|civic| !address.other_unit_civics.contains(civic))
                .map(|civic| {
                    let end_letter = range.end_letter.filter(|_| civic == range.end);
                    let (suffix, letter_units) = match end_letter {
                        _ if civic == range.start => {
                            (address.suffix.clone(), address.letter_units.clone())
                        }
                        Some(EndLetter::Unit(unit)) => (None, vec![unit.to_string()]),
                        Some(EndLetter::Suffix(suffix)) => (Some(suffix.to_string()), vec![]),
                        None => (None, vec![]),
                    };
                    PrAddress {
                        civic,
                        simple: true,
                        suffix,
                        letter_units,
                        ..address.clone()
                    }
                })
                .collect(),
            _ => vec![address],
        })
        .collect()
}

/// Set whether one of the units of each property registry address has addresses on several streets (e.g. 8 Rue les
/// Pins and 355 Rue les Érables, two buildings of a unit): the property registry has a single point for them, each
/// one having its own door
pub(super) fn set_on_several_streets(addresses: &mut [PrAddress]) {
    let mut streets_by_unit: HashMap<String, HashSet<String>> = HashMap::new();
    for address in addresses.iter() {
        for id in address.unit_ids() {
            streets_by_unit
                .entry(id.to_string())
                .or_default()
                .insert(address.street_name.clone());
        }
    }
    for address in addresses {
        let on_several_streets = address.unit_ids().any(|id| streets_by_unit[id].len() > 1);
        address.on_several_streets = on_several_streets;
    }
}

/// Apartment number without its leading zeros (0004 is 4), as is when it has only zeros
fn without_leading_zeros(apartment: &str) -> &str {
    match apartment.trim_start_matches('0') {
        "" => apartment,
        number => number,
    }
}

/// Units in the numeric civic letters of a property registry address: the start letter (38 and 1 is unit 1 of
/// 38), every unit of a range on the same civic number (38-1 - 38-3 is units 1 to 3 of 38), none when the
/// letters are not numeric
fn pr_letter_units(
    civic_start: i32,
    letter_start: Option<&str>,
    civic_end: Option<i32>,
    letter_end: Option<&str>,
) -> Vec<String> {
    let Some(start) = letter_start.and_then(|l| l.parse::<u32>().ok()) else {
        return vec![];
    };
    let end = letter_end
        .and_then(|l| l.parse::<u32>().ok())
        .filter(|end| {
            civic_end.unwrap_or(civic_start) == civic_start
                && (start..start + MAX_LETTER_UNITS).contains(end)
        })
        .unwrap_or(start);
    (start..=end).map(|unit| unit.to_string()).collect()
}

/// Whether a property registry address is a range on a single civic number from the address without unit to a unit
/// in a numeric civic letter (38 - 38-3): 38 and some of its units, which the range does not list (they can be 1
/// to 3, or only 3). The address is then simple, combined with the units its civic number has in the RQA.
fn is_range_to_unit(
    civic_start: i32,
    letter_start: Option<&str>,
    civic_end: Option<i32>,
    letter_end: Option<&str>,
) -> bool {
    letter_start.is_none()
        && civic_end.unwrap_or(civic_start) == civic_start
        && letter_end.is_some_and(|letter| letter.parse::<u32>().is_ok())
}

/// Whether a property registry address is a range on a single civic number from the address without civic suffix
/// to the one with a civic suffix of one letter (79 - 79-A): 79 and 79A. The address is then simple, combined with
/// the RQA address without suffix at its civic number; the one with the suffix is a distinct address, combined on
/// its own when the RQA has it (see `separate_suffixes`).
fn is_range_to_suffix(
    civic_start: i32,
    letter_start: Option<&str>,
    civic_end: Option<i32>,
    letter_end: Option<&str>,
) -> bool {
    letter_start.is_none()
        && civic_end.unwrap_or(civic_start) == civic_start
        && letter_suffix(letter_end, false).is_some()
}

/// Civic suffixes, in uppercase, of a property registry address with a single civic number, no unit, and a civic
/// suffix of one letter (310-A: A) or a range of them (226-A - 226-D: A, B, C and D): each one is a distinct address
/// (310A), combined with the RQA address with this suffix at its civic number; none for any other address
///
/// * `single_civic` - Whether the address has no unit (`address_app_number`) nor civic number range
fn suffix_address_letters(
    letter_start: Option<&str>,
    letter_end: Option<&str>,
    single_civic: bool,
) -> Vec<String> {
    let Some(start) = letter_suffix(letter_start, false).filter(|_| single_civic) else {
        return vec![];
    };
    match (letter_end, letter_suffix(letter_end, false)) {
        (None, _) => vec![start],
        (Some(_), Some(end)) if end >= start => (start.as_bytes()[0]..=end.as_bytes()[0])
            .map(|letter| char::from(letter).to_string())
            .collect(),
        _ => vec![],
    }
}

/// Label of a property registry address on the map: its civic number with its civic letter (38A), its units
/// in the numeric civic letters (1-38, 1-38 à 3-38), its civic number only with apartment numbers, or its plain
/// civic number range (7 à 19)
pub(super) fn address_label(address: &PrAddress) -> String {
    let civic = address.civic;
    if let Some(range) = address.range.filter(|range| range.plain) {
        return format!("{} à {}", range.start, range.end);
    }
    match address.letter_units.as_slice() {
        [] => format!("{civic}{}", address.suffix.as_deref().unwrap_or_default()),
        _ if address.apartment.is_some() => civic.to_string(),
        [unit] => format!("{unit}-{civic}"),
        [first, .., last] => format!("{first}-{civic} à {last}-{civic}"),
    }
}

/// Property registry addresses of the used units (see `get_full_pr_used_units_view`) by municipality code: of the
/// municipality, or of the municipalities of the units and current RQA addresses in the bounds, with the civic numbers
/// of the units and RQA addresses in the bounds (the RQA addresses without property registry address are found with
/// them, see `rqa_in_bounds`)
pub(in crate::db::combined) async fn pr_addresses(
    area: Area,
) -> Result<HashMap<i32, Vec<PrAddress>>> {
    let pool = get_shared_pool().await;
    let units = get_full_pr_used_units_view();
    let addresses = get_full_pr_addresses_table();
    // Civic numbers by municipality of the units and RQA addresses in the bounds, none for a municipality
    let civics: Option<HashSet<(i32, i32)>> = match area {
        Area::Bounds(bounds, only_code) => Some(
            bounds
                .into_iter()
                .fold(
                    sqlx::query_as(&format!(
                        "SELECT DISTINCT a.code_int, a.address_civic_number_start FROM {units} p \
                         JOIN {addresses} a ON a.id_provinc = p.id_provinc \
                         WHERE p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography \
                         AND a.address_civic_number_start IS NOT NULL AND a.code_int IS NOT NULL \
                         UNION SELECT municipality_code, numero_municipal FROM {} \
                         WHERE geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography AND NOT {} \
                         AND municipality_code IS NOT NULL AND numero_municipal IS NOT NULL",
                        get_full_rqa_table(),
                        is_ended_sql("date_fin")
                    )),
                    |query, value| query.bind(value),
                )
                .fetch_all(&pool)
                .await?
                .into_iter()
                .filter(|&(code, _): &(i32, i32)| only_code.is_none_or(|only| code == only))
                .collect(),
        ),
        Area::Municipality(_) => None,
    };
    // The municipalities and civic numbers are compared to arrays with `= ANY`, which postgres_fdw sends to the
    // remote server with the whole query (unlike a join to a local table or to `unnest`, read row by row on the
    // remote server): each municipality is compared to each civic number, the other pairs being filtered below. On
    // a local property registry, the rows of the municipalities are compared to the whole array of civic numbers
    // once the prepared statement has a generic plan: a few seconds in a city
    let (filter, in_bounds) = match area {
        Area::Bounds(..) => (
            "a.code_int = ANY($5::int[]) AND a.address_civic_number_start = ANY($6::int[])",
            "p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography",
        ),
        Area::Municipality(_) => ("a.code_int = $1", "true"),
    };
    let sql = format!(
        r#"
        SELECT a.code_int, a.id_provinc, upper(a.address_street_name) AS short_name,
            a.address_civic_number_start AS civic,
            a.address_civic_letter_start IS NULL AND a.address_civic_number_end IS NULL AS simple,
            a.address_app_number AS apartment,
            a.address_civic_letter_start AS letter_start, a.address_civic_number_end AS civic_end,
            a.address_civic_letter_end AS letter_end,
            a.address_civic_letter_start IS NULL AND a.address_civic_letter_end IS NULL
                AND a.address_app_number IS NULL AS plain,
            a.address_app_number IS NULL
                AND (a.address_civic_letter_start IS NOT NULL OR a.address_civic_letter_end IS NOT NULL)
                AND COALESCE(a.address_civic_letter_start, '1') ~ '^([0-9]+|[A-Za-z])$'
                AND COALESCE(a.address_civic_letter_end, '1') ~ '^([0-9]+|[A-Za-z])$' AS lettered,
            a.address_app_number IS NULL AND (a.address_civic_number_end IS NULL
                OR a.address_civic_number_end = a.address_civic_number_start) AS single_civic,
            COALESCE(p.building_flats, 0) > 0 AS has_flats, p.code_lien_physique AS physical_link,
            ST_X(p.geog::geometry) AS lon, ST_Y(p.geog::geometry) AS lat,
            COALESCE(p.geog_changed_entrance_aligned, false) AS entrance_aligned,
            COALESCE(p.geog_approximate, false) AS approximate,
            p.geog_approximate_max_error_distance_m AS max_error_m,
            {in_bounds} AS in_bounds
        FROM {addresses} a
        JOIN {units} p ON p.id_provinc = a.id_provinc
        WHERE {filter} AND a.address_civic_number_start IS NOT NULL
            AND p.geog IS NOT NULL AND a.address_street_name IS NOT NULL
        "#
    );
    let query = sqlx::query(&sql);
    let query = match area {
        Area::Bounds(bounds, _) => {
            let (codes, numbers): (HashSet<i32>, HashSet<i32>) =
                civics.iter().flatten().copied().unzip();
            bounds
                .into_iter()
                .fold(query, |query, value| query.bind(value))
                .bind(Vec::from_iter(codes))
                .bind(Vec::from_iter(numbers))
        }
        Area::Municipality(code) => query.bind(code),
    };
    let rows = query.fetch_all(&pool).await?.into_iter().filter(|row| {
        civics
            .as_ref()
            .is_none_or(|civics| civics.contains(&(row.get("code_int"), row.get("civic"))))
    });
    let mut by_code: HashMap<i32, Vec<sqlx::postgres::PgRow>> = HashMap::new();
    for row in rows {
        by_code.entry(row.get("code_int")).or_default().push(row);
    }
    // A municipality of the area without property registry address at these civic numbers is kept, without address:
    // its RQA addresses without property registry address are found with it
    let area_codes: HashSet<i32> = match area {
        Area::Bounds(..) => civics.iter().flatten().map(|(code, _)| *code).collect(),
        Area::Municipality(code) => HashSet::from([code]),
    };
    for code in area_codes {
        by_code.entry(code).or_default();
    }
    let mut addresses = HashMap::new();
    for (code, rows) in by_code {
        // The full street names (with generic, link and orientation) are only in the street names view.
        // All the names of the municipality: filtering them by the ids of the rows (`&&`) compares
        // every pair of ids, much slower than reading them all
        let names: Vec<(String, Vec<String>)> = sqlx::query_as(&format!(
            "SELECT street_name, id_provincs FROM {} WHERE municipality_code = $1",
            get_full_pr_street_names_view()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        let mut names_by_id: HashMap<&str, Vec<&String>> = HashMap::new();
        for (name, ids) in &names {
            for id in ids {
                names_by_id.entry(id).or_default().push(name);
            }
        }
        let ranges: Vec<Option<CivicRange>> = rows.iter().map(row_range).collect();
        let units_by_civic = single_civic_units(code, &ranges).await?;
        let closest =
            closest_unit_keys(code, &rows, &ranges, &units_by_civic, &names_by_id).await?;
        let no_keys = vec![];
        let closest_of = |id: &str, short_name: &str| {
            closest
                .get(&(id.to_string(), short_name.to_string()))
                .unwrap_or(&no_keys)
        };
        let mut code_addresses = Vec::new();
        for (row, range) in rows.iter().zip(ranges) {
            let id: String = row.get("id_provinc");
            let short_name: String = row.get("short_name");
            let suffix_letters = suffix_address_letters(
                row.get::<Option<String>, _>("letter_start").as_deref(),
                row.get::<Option<String>, _>("letter_end").as_deref(),
                row.get("single_civic"),
            );
            // One address per civic suffix which makes a distinct address, else the address with its civic letter
            let suffixes: Vec<Option<String>> = if suffix_letters.is_empty() {
                vec![row
                    .get::<Option<String>, _>("letter_start")
                    .filter(|letter| letter.parse::<u32>().is_err())]
            } else {
                suffix_letters.iter().cloned().map(Some).collect()
            };
            let letter_units = pr_letter_units(
                row.get("civic"),
                row.get("letter_start"),
                row.get("civic_end"),
                row.get("letter_end"),
            );
            // The units in the numeric civic letters of a single civic number are combined with the RQA and OSM
            // units at this civic number (see `get_matched_addresses_geojson`), as those of a range to a unit; a
            // range to a civic suffix is the address without suffix, the one with it being combined on its own; an
            // address with a civic suffix is a distinct address (see `PrAddress::distinct_suffix`); an apartment
            // number is the one of the address without unit (see `PrAddress::apartment`)
            let simple = row.get("simple")
                || !suffix_letters.is_empty()
                || (row.get("single_civic")
                    && suffixes == [None]
                    && (!letter_units.is_empty()
                        || is_range_to_unit(
                            row.get("civic"),
                            row.get::<Option<String>, _>("letter_start").as_deref(),
                            row.get("civic_end"),
                            row.get::<Option<String>, _>("letter_end").as_deref(),
                        )
                        || is_range_to_suffix(
                            row.get("civic"),
                            row.get::<Option<String>, _>("letter_start").as_deref(),
                            row.get("civic_end"),
                            row.get::<Option<String>, _>("letter_end").as_deref(),
                        )));
            // Civic numbers of the range of other units on the same street, not on another homonym street
            let other_unit_civics: Vec<i32> = range
                .filter(expandable)
                .into_iter()
                .flat_map(|range| range.civics())
                .filter(|civic| {
                    units_by_civic
                        .get(&(short_name.clone(), *civic))
                        .is_some_and(|units| {
                            units.iter().any(|(unit, _)| {
                                *unit != id
                                    && !other_homonym_street(
                                        closest_of(&id, &short_name),
                                        closest_of(unit, &short_name),
                                    )
                            })
                        })
                })
                .collect();
            for (name, suffix) in names_by_id
                .get(id.as_str())
                .into_iter()
                .flatten()
                .flat_map(|name| suffixes.iter().map(move |suffix| (name, suffix)))
            {
                if !name.to_uppercase().contains(&short_name) {
                    continue;
                }
                code_addresses.push(PrAddress {
                    id_provinc: id.clone(),
                    street_name: (*name).clone(),
                    civic: row.get("civic"),
                    simple,
                    suffix: suffix.clone(),
                    letter_units: letter_units.clone(),
                    apartment: row
                        .get::<Option<String>, _>("apartment")
                        .map(|apartment| without_leading_zeros(&apartment).to_string()),
                    other_units: vec![],
                    physical_link: row
                        .get::<Option<i16>, _>("physical_link")
                        .and_then(PhysicalLink::from_code),
                    is_door: false,
                    doors_to_check: false,
                    has_flats: row.get("has_flats"),
                    lon: row.get("lon"),
                    lat: row.get("lat"),
                    entrance_aligned: row.get("entrance_aligned"),
                    approximation: row.get::<bool, _>("approximate").then(|| Approximation {
                        max_error_m: row.get("max_error_m"),
                    }),
                    in_bounds: row.get("in_bounds"),
                    range,
                    other_unit_civics: other_unit_civics.clone(),
                    rqa_id: None,
                    moved: false,
                    to_place: false,
                    on_several_streets: false,
                });
            }
        }
        addresses.insert(code, code_addresses);
    }
    Ok(addresses)
}

/// Civic number range of a row of `pr_addresses`, none when the address has a single civic number
fn row_range(row: &sqlx::postgres::PgRow) -> Option<CivicRange> {
    let start: i32 = row.get("civic");
    row.get::<Option<i32>, _>("civic_end")
        .filter(|end| *end > start)
        .map(|end| {
            let lettered: bool = row.get("lettered");
            let end_letter = row
                .get::<Option<String>, _>("letter_end")
                .filter(|_| lettered)
                .and_then(|letter| {
                    letter.parse().map(EndLetter::Unit).ok().or_else(|| {
                        let suffix = letter.chars().next()?.to_ascii_uppercase();
                        Some(EndLetter::Suffix(suffix))
                    })
                });
            CivicRange {
                start,
                end,
                plain: row.get("plain"),
                lettered,
                end_letter,
            }
        })
}

/// Ids and (longitude, latitude) points of units by short street name (upper case) and civic number
type UnitsByCivic = HashMap<(String, i32), Vec<(String, Option<(f64, f64)>)>>;

/// Used units (see `get_full_pr_used_units_view`) of the property registry addresses with a single civic number (not a
/// range) at the civic numbers of the expanded ranges (see `expandable`) of the municipality, with their
/// (longitude, latitude) point, by short street name (upper case) and civic number
async fn single_civic_units(code: i32, ranges: &[Option<CivicRange>]) -> Result<UnitsByCivic> {
    let civics: Vec<i32> = ranges
        .iter()
        .flatten()
        .filter(|range| expandable(range))
        .flat_map(|range| range.civics())
        .collect();
    if civics.is_empty() {
        return Ok(HashMap::new());
    }
    // The civic numbers are compared to an array with `= ANY`, sent to the remote server with the whole query (see
    // `pr_addresses`): with `IN (SELECT unnest(...))`, once the prepared statement has a generic plan, the unit of
    // each address is read from the remote server on its own.
    // (short street name, civic number, id, longitude, latitude)
    type Row = (String, i32, String, Option<f64>, Option<f64>);
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT DISTINCT upper(a.address_street_name), a.address_civic_number_start, a.id_provinc, \
         ST_X(p.geog::geometry), ST_Y(p.geog::geometry) FROM {} a JOIN {} p ON p.id_provinc = a.id_provinc \
         WHERE a.code_int = $1 AND p.code_int = $1 AND a.address_civic_number_end IS NULL \
         AND a.address_street_name IS NOT NULL AND a.address_civic_number_start = ANY($2::int[])",
        get_full_pr_addresses_table(),
        get_full_pr_used_units_view()
    ))
    .bind(code)
    .bind(&civics)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut units = UnitsByCivic::new();
    for (name, civic, id, lon, lat) in rows {
        units
            .entry((name, civic))
            .or_default()
            .push((id, lon.zip(lat)));
    }
    Ok(units)
}

/// Street keys of each property registry address: the key of its linked section on a street in sections,
/// none when it is on a street in sections without a link (doubtful), else the keys of its street name; and
/// the keys of its street name in every case. Only the links to the combined streets of the municipality are
/// read: a street of the same name in sections in another municipality does not make its addresses doubtful.
pub(in crate::db::combined) async fn pr_keys(
    code: i32,
    addresses: &[PrAddress],
) -> Result<Vec<(Vec<String>, Vec<String>)>> {
    let names: Vec<&String> = addresses.iter().map(|a| &a.street_name).collect();
    // `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let links: Vec<(String, String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT l.source_id, l.source_street_name, {name} FROM {} l \
         JOIN {} c ON c.id = l.combined_street_id \
         WHERE l.source = 'pr' AND c.municipality_code = $2 \
         AND l.source_street_name IN (SELECT unnest($1::varchar[]))",
        get_full_combined_street_source_links_table(),
        get_full_combined_streets_table(),
        name = section_name_sql("c", "rqrr_name")
    ))
    .bind(&names)
    .bind(code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let linked_names: HashSet<&str> = links.iter().map(|(_, name, _)| name.as_str()).collect();
    let sections: HashMap<(&str, &str), &Option<String>> = links
        .iter()
        .map(|(id, name, section)| ((id.as_str(), name.as_str()), section))
        .collect();
    let keys_by_name = keys_by_pr_name(code).await?;
    Ok(addresses
        .iter()
        .map(|address| {
            let name_keys = keys_by_name
                .get(&address.street_name)
                .cloned()
                .unwrap_or_default();
            let section = address
                .unit_ids()
                .find_map(|id| sections.get(&(id, address.street_name.as_str())));
            let keys = match section {
                Some(section) => section.iter().map(|n| street_key(n, code)).collect(),
                None if linked_names.contains(address.street_name.as_str()) => vec![],
                None => name_keys.clone(),
            };
            (keys, name_keys)
        })
        .collect())
}

/// Street keys of the units of the expanded ranges (see `expandable`) and of the other units at their civic numbers
/// (see `single_civic_units`), on their closest homonym street (see `homonyms`), by id and short street name
async fn closest_unit_keys(
    code: i32,
    rows: &[sqlx::postgres::PgRow],
    ranges: &[Option<CivicRange>],
    units_by_civic: &UnitsByCivic,
    names_by_id: &HashMap<&str, Vec<&String>>,
) -> Result<HashMap<(String, String), Vec<String>>> {
    let keys_by_name = keys_by_pr_name(code).await?;
    let mut units: Vec<((String, String), (f64, f64))> = rows
        .iter()
        .zip(ranges)
        .filter(|(_, range)| range.is_some_and(|range| expandable(&range)))
        .map(|(row, _)| {
            let id = (row.get("id_provinc"), row.get("short_name"));
            (id, (row.get("lon"), row.get("lat")))
        })
        .collect();
    for ((name, _), civic_units) in units_by_civic {
        units.extend(
            civic_units
                .iter()
                .filter_map(|(id, point)| point.map(|point| ((id.clone(), name.clone()), point))),
        );
    }
    let unit_keys: Vec<Vec<String>> = units
        .iter()
        .map(|((id, short_name), _)| {
            names_by_id
                .get(id.as_str())
                .into_iter()
                .flatten()
                .filter(|name| name.to_uppercase().contains(short_name))
                .flat_map(|name| keys_by_name.get(*name).into_iter().flatten().cloned())
                .collect()
        })
        .collect();
    let closest = closest_homonym_keys(
        code,
        &units
            .iter()
            .zip(&unit_keys)
            .map(|((_, point), keys)| (*point, keys.as_slice()))
            .collect::<Vec<_>>(),
    )
    .await?;
    Ok(units.into_iter().map(|(id, _)| id).zip(closest).collect())
}

/// Street keys of each full property registry street name of the municipality (see `get_pr_names_by_key`)
async fn keys_by_pr_name(code: i32) -> Result<HashMap<String, Vec<String>>> {
    let mut keys_by_name: HashMap<String, Vec<String>> = HashMap::new();
    for (key, names) in get_pr_names_by_key(code).await? {
        for name in names {
            keys_by_name.entry(name).or_default().push(key.clone());
        }
    }
    Ok(keys_by_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_label() {
        let plain_range = CivicRange {
            start: 38,
            end: 42,
            plain: true,
            lettered: false,
            end_letter: None,
        };
        let cases = [
            ("civic only", None, vec![], None, "38"),
            ("suffix", Some("A"), vec![], None, "38A"),
            ("unit", None, vec!["1"], None, "1-38"),
            (
                "range of units",
                None,
                vec!["1", "2", "3"],
                None,
                "1-38 à 3-38",
            ),
            ("plain range", None, vec![], Some(plain_range), "38 à 42"),
            (
                "range with a letter",
                Some("A"),
                vec![],
                Some(CivicRange {
                    plain: false,
                    ..plain_range
                }),
                "38A",
            ),
        ];
        for (name, suffix, units, range, expected) in cases {
            let address = PrAddress {
                id_provinc: String::new(),
                street_name: String::new(),
                civic: 38,
                simple: false,
                letter_units: units.into_iter().map(String::from).collect(),
                apartment: None,
                other_units: vec![],
                physical_link: None,
                is_door: false,
                doors_to_check: false,
                suffix: suffix.map(String::from),
                has_flats: false,
                lon: 0.0,
                lat: 0.0,
                entrance_aligned: false,
                approximation: None,
                in_bounds: true,
                range,
                other_unit_civics: vec![],
                rqa_id: None,
                moved: false,
                to_place: false,
                on_several_streets: false,
            };
            assert_eq!(address_label(&address), expected, "{name}");
        }
    }

    #[test]
    fn test_set_on_several_streets() {
        // (description, unit, other units merged with it, street name, expected)
        let cases = [
            ("first street of a unit", "1", vec![], "rue A", true),
            ("other street of the unit", "1", vec![], "rue B", true),
            ("unit with one address", "2", vec![], "rue A", false),
            ("unit with two addresses", "3", vec![], "rue A", false),
            ("on the same street", "3", vec![], "rue A", false),
            ("first unit of a building", "4", vec!["5"], "rue A", true),
            ("street of its other unit", "5", vec![], "rue B", true),
        ];
        let mut addresses: Vec<PrAddress> = cases
            .iter()
            .map(|(_, unit, other_units, street, _)| PrAddress {
                id_provinc: unit.to_string(),
                street_name: street.to_string(),
                other_units: other_units
                    .iter()
                    .map(|other| OtherUnit {
                        id_provinc: other.to_string(),
                        point: (0.0, 0.0),
                        on_door: false,
                        approximation: None,
                    })
                    .collect(),
                ..range_address(8, 8)
            })
            .collect();
        set_on_several_streets(&mut addresses);
        for (address, (description, _, _, _, expected)) in addresses.iter().zip(cases) {
            assert_eq!(address.on_several_streets, expected, "{description}");
        }
    }

    #[test]
    fn test_expand_ranges() {
        let range = |start, end, plain| {
            Some(CivicRange {
                start,
                end,
                plain,
                lettered: false,
                end_letter: None,
            })
        };
        let cases = [
            ("no range", None, vec![], vec![7]),
            ("plain", range(7, 13, true), vec![], vec![7, 9, 11, 13]),
            (
                "other parity at the end",
                range(7, 10, true),
                vec![],
                vec![7, 9],
            ),
            (
                "civic of another unit",
                range(7, 13, true),
                vec![9],
                vec![7, 11, 13],
            ),
            ("not plain", range(7, 13, false), vec![], vec![7]),
            (
                "longest",
                range(1, 1 + MAX_RANGE_LENGTH, true),
                vec![],
                (1..=1 + MAX_RANGE_LENGTH).step_by(2).collect(),
            ),
            (
                "too long",
                range(1, 2 + MAX_RANGE_LENGTH, true),
                vec![],
                vec![1],
            ),
        ];
        for (name, range, other_unit_civics, expected) in cases {
            let address = PrAddress {
                id_provinc: String::new(),
                street_name: String::new(),
                civic: range.map_or(7, |range| range.start),
                simple: range.is_none(),
                letter_units: vec![],
                apartment: None,
                other_units: vec![],
                physical_link: None,
                is_door: false,
                doors_to_check: false,
                suffix: None,
                has_flats: false,
                lon: 0.0,
                lat: 0.0,
                entrance_aligned: false,
                approximation: None,
                in_bounds: true,
                range,
                other_unit_civics,
                rqa_id: None,
                moved: false,
                to_place: false,
                on_several_streets: false,
            };
            let expanded = expand_ranges(vec![address]);
            let civics: Vec<i32> = expanded.iter().map(|address| address.civic).collect();
            assert_eq!(civics, expected, "{name}");
            let simple = expanded.iter().all(|a| a.simple);
            assert_eq!(
                simple,
                expected.len() > 1 || range.is_none(),
                "{name}: simple"
            );
        }
    }

    #[test]
    fn test_expand_lettered_ranges() {
        // (description, civic suffix and units of the address, end letter, whether lettered, expected label of each
        // civic number)
        let cases = [
            (
                "unit at the start",
                None,
                vec!["1"],
                None,
                true,
                vec!["1-1749", "1751", "1753"],
            ),
            (
                "suffix at the start",
                Some("A"),
                vec![],
                None,
                true,
                vec!["1749A", "1751", "1753"],
            ),
            (
                "unit at the end",
                None,
                vec![],
                Some(EndLetter::Unit(2)),
                true,
                vec!["1749", "1751", "2-1753"],
            ),
            (
                "suffix at the end",
                None,
                vec![],
                Some(EndLetter::Suffix('B')),
                true,
                vec!["1749", "1751", "1753B"],
            ),
            (
                "unit at the start and at the end",
                None,
                vec!["1"],
                Some(EndLetter::Unit(2)),
                true,
                vec!["1-1749", "1751", "2-1753"],
            ),
            // The address is kept as it is, with its civic letter
            (
                "not lettered",
                Some("A"),
                vec![],
                None,
                false,
                vec!["1749A"],
            ),
        ];
        for (description, suffix, units, end_letter, lettered, expected) in cases {
            let address = PrAddress {
                suffix: suffix.map(String::from),
                letter_units: units.into_iter().map(String::from).collect(),
                range: Some(CivicRange {
                    start: 1749,
                    end: 1753,
                    plain: false,
                    lettered,
                    end_letter,
                }),
                ..range_address(1749, 1753)
            };
            let expanded = expand_ranges(vec![address]);
            let labels: Vec<String> = expanded
                .iter()
                .map(|address| {
                    address_label(&PrAddress {
                        range: None,
                        ..address.clone()
                    })
                })
                .collect();
            assert_eq!(labels, expected, "{description}");
            assert_eq!(
                expanded.iter().all(|address| address.simple),
                lettered,
                "{description}: simple"
            );
        }
    }

    #[test]
    fn test_suffix_address_letters() {
        // (description, civic letter, end civic letter, single civic number without unit, expected suffixes)
        let cases = [
            ("suffix", Some("A"), None, true, "A"),
            ("lowercase suffix", Some("b"), None, true, "B"),
            ("range of suffixes", Some("A"), Some("D"), true, "A B C D"),
            ("range of one suffix", Some("A"), Some("A"), true, "A"),
            ("decreasing range", Some("C"), Some("A"), true, ""),
            ("range to a unit", Some("A"), Some("2"), true, ""),
            ("unit in the civic letter", Some("1"), None, true, ""),
            ("no civic letter", None, Some("A"), true, ""),
            ("unit or civic number range", Some("A"), None, false, ""),
        ];
        for (description, start, end, single_civic, expected) in cases {
            assert_eq!(
                suffix_address_letters(start, end, single_civic).join(" "),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_is_range_to_suffix() {
        // (description, civic number, civic letter, end civic number, end civic letter, expected)
        let cases = [
            ("to a suffix", 79, None, Some(79), Some("A"), true),
            ("to a lowercase suffix", 79, None, None, Some("b"), true),
            ("from a suffix", 79, Some("A"), Some(79), Some("B"), false),
            ("suffix alone", 79, Some("A"), Some(79), Some("A"), false),
            (
                "to a suffix of another civic",
                79,
                None,
                Some(81),
                Some("A"),
                false,
            ),
            ("to a unit", 79, None, Some(79), Some("1"), false),
            ("to two letters", 79, None, Some(79), Some("AA"), false),
            ("civic range", 79, None, Some(81), None, false),
            ("civic alone", 79, None, None, None, false),
        ];
        for (description, civic, start, civic_end, end, expected) in cases {
            assert_eq!(
                is_range_to_suffix(civic, start, civic_end, end),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_is_range_to_unit() {
        // (description, civic number, civic letter, end civic number, end civic letter, expected)
        let cases = [
            ("to a unit", 58, None, Some(58), Some("1"), true),
            (
                "to a unit, without end civic",
                58,
                None,
                None,
                Some("3"),
                true,
            ),
            ("from a unit", 58, Some("1"), Some(58), Some("3"), false),
            (
                "to a unit of another civic",
                58,
                None,
                Some(60),
                Some("1"),
                false,
            ),
            ("to a letter", 58, None, Some(58), Some("C"), false),
            ("from a letter", 58, Some("A"), Some(58), Some("2"), false),
            ("civic range", 58, None, Some(60), None, false),
            ("civic alone", 58, None, None, None, false),
        ];
        for (description, civic, start, civic_end, end, expected) in cases {
            assert_eq!(
                is_range_to_unit(civic, start, civic_end, end),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_pr_letter_units() {
        let cases = [
            ("letter", 38, Some("A"), None, None, vec![]),
            ("no letter", 38, None, Some(40), None, vec![]),
            ("unit", 38, Some("1"), None, None, vec!["1"]),
            (
                "range",
                38,
                Some("1"),
                Some(38),
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "range without end civic",
                38,
                Some("1"),
                None,
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "on another civic",
                38,
                Some("1"),
                Some(40),
                Some("3"),
                vec!["1"],
            ),
            ("reversed", 38, Some("3"), Some(38), Some("1"), vec!["3"]),
            ("too long", 38, Some("1"), Some(38), Some("500"), vec!["1"]),
            ("letter end", 38, Some("1"), Some(38), Some("C"), vec!["1"]),
        ];
        for (name, civic, start, civic_end, end, expected) in cases {
            assert_eq!(
                pr_letter_units(civic, start, civic_end, end),
                expected,
                "{name}"
            );
        }
    }
}
