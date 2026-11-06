//! OSM addresses of the map: whether a combined address is already in OSM, and how to add it

use super::*;
use shared::types::address_validation::distance_meters;
use shared::utils::format_postal_code_with_space;

use crate::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table, get_full_buildings_table,
    get_full_streets_table as get_full_osm_streets_table,
};

/// Largest distance, in metres, between a combined address and its OSM address: the combined point
/// is on the door, farther the OSM address is to correct or confirm
pub(super) const MAX_OSM_DISTANCE_M: f64 = 1.0;
/// Largest distance, in metres, of an OSM address on another section of the street (its OSM street has
/// another discriminator): farther, it is another address with the same civic number on another section
/// (e.g. a route through several former municipalities), not this address on the wrong section
pub(super) const MAX_OTHER_SECTION_DISTANCE_M: f64 = 200.0;
/// Buffer, in metres, around the OSM buildings having an entrance: a combined address within it goes
/// on an entrance (in the iD editor), otherwise it is added as a node
const BUILDING_BUFFER_M: f64 = 2.0;

/// OSM address point (a node, or the center of a way or relation)
pub(super) struct OsmAddress {
    pub(super) osm_id: String,
    /// `node`, `way` or `relation`
    pub(super) element_type: String,
    /// Tagged `entrance` or `routing:entrance`: the address on a door of the building
    pub(super) entrance: bool,
    /// `addr:unit`
    pub(super) unit: Option<String>,
    /// `addr:postcode`
    pub(super) postcode: Option<String>,
    /// `addr:city`
    pub(super) city: Option<String>,
    pub(super) lon: f64,
    pub(super) lat: f64,
}

/// OSM addresses with a numeric housenumber and a street, by street key and civic number
pub(super) type OsmAddresses = HashMap<(String, i32), Vec<OsmAddress>>;

/// OSM addresses by the key of their street name, and by the key of this name without its
/// discriminator, to find an address on another section of a street in sections
pub(super) struct OsmIndex {
    pub(super) by_key: OsmAddresses,
    pub(super) by_base_key: OsmAddresses,
}

/// OSM addresses of the municipality with the civic numbers, by street key (of the OSM street name) and civic
/// number
///
/// * `code` - Municipality code
/// * `civics` - Civic numbers of the property registry addresses
pub(super) async fn osm_addresses(code: i32, civics: &[i32]) -> Result<OsmIndex> {
    // The street of an address is the name of the closest OSM street with its `addr:street` as name: its
    // `official_name` when present, which has the discriminator of a street in sections, as in
    // `osm_street_names_by_municipality_code`. The housenumber is compared as text: a cast of the non
    // numeric housenumbers would fail.
    let rows = sqlx::query(&format!(
        "SELECT a.osm_id, a.element_type, COALESCE(s.street_name, a.street) AS street, a.housenumber, \
         (a.entrance IS NOT NULL OR a.routing_entrance IS NOT NULL) AS entrance, NULLIF(a.unit, '') AS unit, \
         NULLIF(a.postcode, '') AS postcode, NULLIF(a.city, '') AS city, ST_X(a.geog::geometry) AS lon, ST_Y(a.geog::geometry) AS lat FROM {addresses} a \
         LEFT JOIN LATERAL (SELECT COALESCE(NULLIF(s.official_name, ''), s.name) AS street_name \
             FROM {streets} s WHERE s.municipality_code = a.municipality_code AND s.name = a.street \
             ORDER BY s.geog <-> a.geog LIMIT 1) s ON true \
         WHERE a.municipality_code = $1 AND a.street IS NOT NULL AND a.geog IS NOT NULL \
         AND a.housenumber IN (SELECT unnest($2::int[])::text)",
        addresses = get_full_osm_addresses_table(),
        streets = get_full_osm_streets_table(),
    ))
    .bind(code)
    .bind(civics)
    .fetch_all(&get_shared_pool(None).await)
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
    };
    for r in &rows {
        let Ok(civic) = r.get::<String, _>("housenumber").parse::<i32>() else {
            continue;
        };
        let street: String = r.get("street");
        let base = street.split(" (").next().unwrap_or(&street);
        for (addresses, name) in [
            (&mut index.by_key, street.as_str()),
            (&mut index.by_base_key, base),
        ] {
            addresses
                .entry((key_of(name), civic))
                .or_default()
                .push(OsmAddress {
                    osm_id: r.get("osm_id"),
                    element_type: r.get("element_type"),
                    entrance: r.get("entrance"),
                    unit: r.get("unit"),
                    postcode: r.get("postcode"),
                    city: r.get("city"),
                    lon: r.get("lon"),
                    lat: r.get("lat"),
                });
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
fn with_distance(address: &OsmAddress, (lon, lat): (f64, f64)) -> OsmDistance<'_> {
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
/// address both on its entrance and on a separate point of interest); without entrance, several points
/// with the same unit are duplicates, otherwise the closest point is kept.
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
    if candidates.iter().any(|address| address.entrance) {
        let entrances = candidates.iter().filter(|a| a.entrance);
        return Some(OsmMatch::Found(closest(
            entrances.map(|a| with_distance(a, point)),
        )));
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

/// Differences of the address tags of an OSM address with its combined address, see `osm_tag_differences`
#[derive(Debug, Default, PartialEq)]
pub(super) struct OsmTagDifferences<'a> {
    /// Address tags missing in OSM, besides `addr:housenumber` and `addr:street` with which the OSM address
    /// is matched
    pub(super) missing: Vec<&'static str>,
    /// `addr:postcode`, when it is not one of the postal codes of the combined address
    pub(super) other_postcode: Option<&'a str>,
}

impl OsmTagDifferences<'_> {
    /// Whether the OSM address has the whole combined address
    pub(super) fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.other_postcode.is_none()
    }
}

/// Differences of the address tags of an OSM address with its combined address: the OSM address must have its
/// postal code and city, the postal code being one of those of the combined address (the spaces and case are
/// ignored); without postal code in the combined address, only its presence is checked
///
/// * `osm` - OSM address matched with the combined address
/// * `postal_codes` - Postal codes of the combined address, with a space
pub(super) fn osm_tag_differences<'a>(
    osm: &'a OsmAddress,
    postal_codes: &[String],
) -> OsmTagDifferences<'a> {
    let missing = [("addr:postcode", &osm.postcode), ("addr:city", &osm.city)]
        .into_iter()
        .filter(|(_, value)| value.is_none())
        .map(|(tag, _)| tag)
        .collect();
    let other_postcode = osm.postcode.as_deref().filter(|postcode| {
        !postal_codes.is_empty() && !postal_codes.contains(&format_postal_code_with_space(postcode))
    });
    OsmTagDifferences {
        missing,
        other_postcode,
    }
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
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    Ok(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_osm_match() {
        let address = |osm_id: &str, lon: f64, entrance: bool, unit: Option<&str>| OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            entrance,
            unit: unit.map(str::to_string),
            postcode: None,
            city: None,
            lon,
            lat: 47.0,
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
            let osm = OsmAddress {
                osm_id: "node/1".to_string(),
                element_type: "node".to_string(),
                entrance: false,
                unit: None,
                postcode: postcode.map(str::to_string),
                city: city.map(str::to_string),
                lon: -61.0,
                lat: 47.0,
            };
            let postal_codes = if with_codes { &codes[..] } else { &[] };
            assert_eq!(
                osm_tag_differences(&osm, postal_codes),
                OsmTagDifferences {
                    missing,
                    other_postcode
                },
                "{label}"
            );
        }
    }
}
