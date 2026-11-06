//! OSM addresses of the map: whether a combined address is already in OSM, and how to add it

use super::*;
use shared::types::address_validation::distance_meters;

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
         ST_X(a.geog::geometry) AS lon, ST_Y(a.geog::geometry) AS lat FROM {addresses} a \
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
                    lon: r.get("lon"),
                    lat: r.get("lat"),
                });
        }
    }
    Ok(index)
}

/// The OSM address closest to a point, with its distance in metres
///
/// * `found` - OSM addresses with the same street key and civic number
/// * `point` - `(lon, lat)` of the combined address
pub(super) fn closest_osm_address(
    found: Option<&Vec<OsmAddress>>,
    (lon, lat): (f64, f64),
) -> Option<(&OsmAddress, f64)> {
    found?
        .iter()
        .map(|address| (address, distance_meters(lat, lon, address.lat, address.lon)))
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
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
    fn test_closest_osm_address() {
        let address = |osm_id: &str, lon: f64| OsmAddress {
            osm_id: osm_id.to_string(),
            element_type: "node".to_string(),
            lon,
            lat: 47.0,
        };
        let found = vec![address("node/1", -61.0001), address("node/2", -61.00001)];
        // (addresses, expected closest id and rounded distance in metres)
        let cases = [(Some(&found), Some(("node/2", 1))), (None, None)];
        for (addresses, expected) in cases {
            let closest = closest_osm_address(addresses, (-61.0, 47.0))
                .map(|(address, distance)| (address.osm_id.as_str(), distance.round() as i32));
            assert_eq!(closest, expected);
        }
    }
}
