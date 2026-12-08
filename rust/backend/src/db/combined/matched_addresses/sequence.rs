//! Civic numbers out of the sequence of their street: a property registry address whose civic number is far from
//! those of the RQA addresses of its street around the point of its unit, while the RQA has it farther on the street
//! (e.g. 5703 Boulevard Rosemont of a unit on the corner of Rue De Normanville, whose neighbours on Boulevard
//! Rosemont are 1274 and 1276, the RQA 5703 Boulevard Rosemont being 5 km away). Its street name, civic number or
//! point is wrong in the property registry: often the street name, the unit being on the corner of another street
//! having this civic number around it (the suggested street).

use super::*;
use crate::db::end_dates::is_ended_sql;

/// Radius, in metres, of the RQA addresses around the point of a unit compared to its civic number: a few lots on
/// each side in a city, where the civic numbers follow each other, while the RQA point of the address itself is within
/// it on the right street (99th percentile of 21 m on the Plateau-Mont-Royal, 245 m on Grosse-Île, where the houses can
/// be far from the road, but the civic numbers of the neighbours also are)
pub(super) const NEIGHBOUR_DISTANCE_M: f64 = 150.0;

/// Smallest number of RQA addresses of its street around the point of a unit for its civic number to be out of
/// sequence: with less, the street around the point is not known well enough
const MIN_NEIGHBOURS: usize = 2;

/// Largest difference between the civic number of an address and the closest one of its street around its point
/// (see `NEIGHBOUR_DISTANCE_M`) for it to be in sequence: about a block in a city, numbered by hundreds
const MAX_CIVIC_GAP: i32 = 100;

/// Largest difference between the civic number of an address and one of another street around its point for this
/// street to be suggested: the same building or a neighbouring lot
const MAX_SUGGESTED_CIVIC_GAP: i32 = 20;

/// RQA address around the point of a unit: its street key and civic number
pub(super) type Neighbour = (String, i32);

/// Whether a civic number on a street is out of sequence among the RQA addresses around its point (see the module),
/// with the RQA street name of the closest civic number of another street with the same parity, if any within
/// `MAX_SUGGESTED_CIVIC_GAP`
///
/// * `key` - Street key of the address
/// * `civic` - Civic number of the address
/// * `neighbours` - RQA addresses within `NEIGHBOUR_DISTANCE_M` of the point of its unit
/// * `names_by_key` - RQA street name of each street key
pub(super) fn out_of_sequence<'a>(
    key: &str,
    civic: i32,
    neighbours: &[Neighbour],
    names_by_key: &HashMap<String, &'a String>,
) -> Option<Option<&'a String>> {
    let gaps_on_street: Vec<i32> = neighbours
        .iter()
        .filter(|(neighbour_key, _)| neighbour_key == key)
        .map(|(_, other)| (other - civic).abs())
        .collect();
    let in_sequence = gaps_on_street.len() < MIN_NEIGHBOURS
        || gaps_on_street.iter().any(|gap| *gap <= MAX_CIVIC_GAP);
    if in_sequence {
        return None;
    }
    let suggested = neighbours
        .iter()
        .filter(|(neighbour_key, other)| {
            neighbour_key != key
                && (other - civic) % 2 == 0
                && (other - civic).abs() <= MAX_SUGGESTED_CIVIC_GAP
        })
        .min_by_key(|(_, other)| (other - civic).abs())
        .and_then(|(neighbour_key, _)| names_by_key.get(neighbour_key).copied());
    Some(suggested)
}

/// Current RQA addresses within `NEIGHBOUR_DISTANCE_M` of each point, with their street key
///
/// * `code` - Municipality code
/// * `points` - (longitude, latitude) points
pub(super) async fn rqa_neighbours(
    code: i32,
    points: &[(f64, f64)],
) -> Result<Vec<Vec<Neighbour>>> {
    let mut neighbours = vec![Vec::new(); points.len()];
    if points.is_empty() {
        return Ok(neighbours);
    }
    let rows: Vec<(i64, String, i32)> = sqlx::query_as(&format!(
        "SELECT p.index, {name}, a.numero_municipal \
         FROM unnest($2::float8[], $3::float8[]) WITH ORDINALITY AS p(lon, lat, index) \
         JOIN {table} a ON ST_DWithin(a.geog, ST_Point(p.lon, p.lat, 4326)::geography, $4) {section} \
         WHERE a.municipality_code = $1 AND NOT {ended} AND a.odonyme_recompose_normal IS NOT NULL",
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        table = get_full_rqa_table(),
        section = rqa_section_join_sql("a", "$1")
    ))
    .bind(code)
    .bind(points.iter().map(|(lon, _)| *lon).collect::<Vec<_>>())
    .bind(points.iter().map(|(_, lat)| *lat).collect::<Vec<_>>())
    .bind(NEIGHBOUR_DISTANCE_M)
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Parsing a street name is costly: one key per distinct name
    let mut keys: HashMap<String, String> = HashMap::new();
    for (index, name, civic) in rows {
        let key = keys
            .entry(name)
            .or_insert_with_key(|name| street_key(name, code))
            .clone();
        // `WITH ORDINALITY` starts at 1
        neighbours[index as usize - 1].push((key, civic));
    }
    Ok(neighbours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_out_of_sequence() {
        let (normanville, rosemont) = (
            "Rue De Normanville".to_string(),
            "Boulevard Rosemont".to_string(),
        );
        let names_by_key: HashMap<String, &String> = [
            ("n".to_string(), &normanville),
            ("r".to_string(), &rosemont),
        ]
        .into();
        let neighbours = |list: &[(&str, i32)]| -> Vec<Neighbour> {
            list.iter()
                .map(|(key, civic)| (key.to_string(), *civic))
                .collect()
        };
        // (label, civic, neighbours, expected)
        let cases = [
            (
                "in sequence",
                1280,
                neighbours(&[("r", 1274), ("r", 1276)]),
                None,
            ),
            (
                "out of sequence, other street suggested",
                5703,
                neighbours(&[("r", 1274), ("r", 1276), ("n", 5705), ("n", 5707)]),
                Some(Some(&normanville)),
            ),
            (
                "out of sequence, other parity not suggested",
                5703,
                neighbours(&[("r", 1274), ("r", 1276), ("n", 5704)]),
                Some(None),
            ),
            (
                "too few neighbours",
                5703,
                neighbours(&[("r", 1274), ("n", 5705)]),
                None,
            ),
            (
                "gap at the limit",
                1376,
                neighbours(&[("r", 1274), ("r", 1276)]),
                None,
            ),
            (
                "suggested gap beyond the limit",
                5703,
                neighbours(&[("r", 1274), ("r", 1276), ("n", 5725)]),
                Some(None),
            ),
        ];
        for (label, civic, neighbours, expected) in cases {
            assert_eq!(
                out_of_sequence("r", civic, &neighbours, &names_by_key),
                expected,
                "{label}"
            );
        }
    }
}
