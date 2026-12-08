//! Homonym streets of the property registry addresses: the street names of a municipality only differing by their
//! discriminator (e.g. `Rue Cherrier (Montréal)` and `Rue Cherrier (L'Île-Bizard)`) all match the property registry
//! street name, which has none. An address is on the one whose RQRR road segments are the closest to its point: its
//! civic number on another homonym street, far away, is another address. Distances between streets, not to the RQA
//! points, so that a house far from its road in the country stays on it.

use super::*;
use crate::db::end_dates::is_ended_sql;
use crate::db::rqrr::connection::get_full_road_segments_table;
use crate::db::rqrr::queries::get_street_names;

/// Whether a street key has a discriminator, in parentheses at its end
fn has_discriminator(key: &str) -> bool {
    key.ends_with(')') && key.contains(" (")
}

/// Keys farther than the closest one of the homonym streets at their distances in meters, none when the
/// distances are tied
fn farther_homonyms(distances: &[(&String, f64)]) -> Vec<String> {
    let Some(closest) = distances.iter().map(|(_, d)| *d).min_by(f64::total_cmp) else {
        return vec![];
    };
    distances
        .iter()
        .filter(|(_, distance)| *distance > closest)
        .map(|(key, _)| (*key).clone())
        .collect()
}

/// Keys of the homonym streets farther from each address than the closest one (see the module): those to remove from
/// its keys. None for an address with less than two keys of RQRR streets with a discriminator.
///
/// * `code` - Municipality code
/// * `addresses` - (longitude, latitude) point and street keys of each address
pub(super) async fn farther_homonym_keys(
    code: i32,
    addresses: &[((f64, f64), &[String])],
) -> Result<Vec<Vec<String>>> {
    let mut names_by_key: HashMap<String, Vec<String>> = HashMap::new();
    for street in get_street_names(code).await? {
        let key = street_key(&street.name, code);
        if has_discriminator(&key) {
            names_by_key.entry(key).or_default().push(street.name);
        }
    }
    // (address index, key, RQRR name) of the addresses with homonym streets
    let mut pairs: Vec<(usize, &String, &String)> = Vec::new();
    for (index, (_, keys)) in addresses.iter().enumerate() {
        let homonyms: Vec<&String> = keys
            .iter()
            .filter(|key| names_by_key.contains_key(*key))
            .collect();
        if homonyms.len() >= 2 {
            for key in homonyms {
                pairs.extend(names_by_key[key].iter().map(|name| (index, key, name)));
            }
        }
    }
    let mut farther = vec![Vec::new(); addresses.len()];
    if pairs.is_empty() {
        return Ok(farther);
    }
    let side = |side: &str| {
        format!(
            "SELECT odonyme_recompose_normal_{side} AS name, geog FROM {} \
             WHERE municipality_code_{side} = $1 AND NOT {} \
             AND odonyme_recompose_normal_{side} IN (SELECT name FROM pair)",
            get_full_road_segments_table(),
            is_ended_sql("date_fin")
        )
    };
    let distances: Vec<Option<f64>> = sqlx::query_scalar(&format!(
        "WITH pair AS (SELECT * FROM unnest($2::float8[], $3::float8[], $4::text[]) WITH ORDINALITY \
         AS p(lon, lat, name, index)), \
         street AS (SELECT name, ST_Collect(geog::geometry)::geography AS geog \
         FROM ({} UNION ALL {}) s GROUP BY name) \
         SELECT ST_Distance(s.geog, ST_Point(p.lon, p.lat, 4326)::geography) \
         FROM pair p LEFT JOIN street s USING (name) ORDER BY p.index",
        side("gauche"),
        side("droite")
    ))
    .bind(code)
    .bind(pairs.iter().map(|(i, ..)| addresses[*i].0 .0).collect::<Vec<_>>())
    .bind(pairs.iter().map(|(i, ..)| addresses[*i].0 .1).collect::<Vec<_>>())
    .bind(pairs.iter().map(|(.., name)| name.as_str()).collect::<Vec<_>>())
    .fetch_all(&get_shared_pool().await)
    .await?;
    // Distance to each homonym street of each address: to the closest of its RQRR names
    let mut by_address: HashMap<usize, HashMap<&String, f64>> = HashMap::new();
    for ((index, key, _), distance) in pairs.iter().zip(distances) {
        if let Some(distance) = distance {
            let closest = by_address
                .entry(*index)
                .or_default()
                .entry(key)
                .or_insert(distance);
            *closest = closest.min(distance);
        }
    }
    for (index, distances) in by_address {
        let distances: Vec<(&String, f64)> = distances.into_iter().collect();
        farther[index] = farther_homonyms(&distances);
    }
    Ok(farther)
}

/// Keys of each address on its closest homonym street: its keys without the farther homonym streets (see
/// `farther_homonym_keys`)
///
/// * `code` - Municipality code
/// * `addresses` - (longitude, latitude) point and street keys of each address
pub(super) async fn closest_homonym_keys(
    code: i32,
    addresses: &[((f64, f64), &[String])],
) -> Result<Vec<Vec<String>>> {
    let farther = farther_homonym_keys(code, addresses).await?;
    Ok(addresses
        .iter()
        .zip(farther)
        .map(|((_, keys), farther)| {
            keys.iter()
                .filter(|key| !farther.contains(key))
                .cloned()
                .collect()
        })
        .collect())
}

/// Whether two units are on distinct homonym streets: both with keys with a discriminator on their closest homonym
/// street (see `closest_homonym_keys`), none in common. Their keys without discriminator (e.g. of a name without it
/// in the property registry) are those of every homonym street; without keys with a discriminator, the street is
/// unknown: taken as the same one.
pub(super) fn other_homonym_street(keys: &[String], other_keys: &[String]) -> bool {
    let homonyms = |keys: &[String]| -> Vec<String> {
        keys.iter()
            .filter(|key| has_discriminator(key))
            .cloned()
            .collect()
    };
    let (homonyms, other_homonyms) = (homonyms(keys), homonyms(other_keys));
    !homonyms.is_empty()
        && !other_homonyms.is_empty()
        && !homonyms.iter().any(|key| other_homonyms.contains(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_discriminator() {
        let cases = [
            ("rue cherrier (montreal)", true),
            ("rue cherrier", false),
            ("rue (sans nom)", true),
            ("rue de l'eglise", false),
        ];
        for (key, expected) in cases {
            assert_eq!(has_discriminator(key), expected, "{key}");
        }
    }

    #[test]
    fn test_other_homonym_street() {
        let keys = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // (label, keys, other keys, expected)
        let cases = [
            ("same street", keys(&["a (x)"]), keys(&["a (x)"]), false),
            ("other homonym", keys(&["a (x)"]), keys(&["a (y)"]), true),
            (
                "one in common",
                keys(&["a (x)", "a (y)"]),
                keys(&["a (y)"]),
                false,
            ),
            (
                "same key without discriminator",
                keys(&["a (x)", "a"]),
                keys(&["a (y)", "a"]),
                true,
            ),
            ("unknown street", keys(&["a"]), keys(&["a (y)"]), false),
            ("other unknown street", keys(&["a (x)"]), keys(&[]), false),
        ];
        for (label, keys, other_keys, expected) in cases {
            assert_eq!(
                other_homonym_street(&keys, &other_keys),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn test_farther_homonyms() {
        let (a, b, c) = ("a".to_string(), "b".to_string(), "c".to_string());
        // (label, distances, expected farther keys)
        let cases = [
            ("none", vec![], vec![]),
            (
                "closest kept",
                vec![(&a, 28.0), (&b, 15957.0), (&c, 22638.0)],
                vec!["b", "c"],
            ),
            (
                "rural, far from the road",
                vec![(&a, 400.0), (&b, 9000.0)],
                vec!["b"],
            ),
            ("tied", vec![(&a, 10.0), (&b, 10.0)], vec![]),
        ];
        for (label, distances, expected) in cases {
            let mut farther = farther_homonyms(&distances);
            farther.sort();
            assert_eq!(farther, expected, "{label}");
        }
    }
}
