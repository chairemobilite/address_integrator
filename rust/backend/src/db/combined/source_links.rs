//! Source addresses and streets (property registry features, OSM addresses, OSM streets) linked to the
//! combined streets of a street in sections (several combined streets with the same name, distinct
//! discriminators). These sources have no discriminator (OSM streets until their `official_name` is added):
//! each address or street is linked to the combined street with the nearest RQRR geometry. Along a road segment
//! with a section on each side, an address is linked to the section of its side. An OSM street naming a single
//! section in its official names is linked to this one (see `official_name_link`).

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{
    get_full_addresses_table as get_full_osm_addresses_table,
    get_full_streets_table as get_full_osm_streets_table,
};
use crate::db::property_registry::connection::{
    get_full_pr_street_names_view, get_full_property_registry_table,
};
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::rqrr::connection::get_full_road_segments_table as get_full_rqrr_table;
use crate::db::rqrr::osm_endpoint_gaps::street_key;

/// Beyond this distance, in meters, a feature is not linked automatically to the nearest street
pub const MAX_AUTO_DISTANCE_METERS: f64 = 200.0;
/// The second nearest street must be at least this many times farther for an automatic link
pub const MIN_DISTANCE_RATIO: f64 = 2.0;

/// Source of the linked addresses and streets, stored in the `source` column of the links table
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkSource {
    /// Property registry feature, identified by its `id_provinc`
    Pr,
    /// OSM address, identified by its id in the OSM addresses table
    Osm,
    /// OSM street (way), identified by its OSM id (`osm_id`, e.g. `way/123`), which a download of the OSM streets
    /// keeps, unlike its id in the OSM streets table; linked by its `name`
    OsmStreet,
}

impl LinkSource {
    pub const ALL: [LinkSource; 3] = [LinkSource::Pr, LinkSource::Osm, LinkSource::OsmStreet];

    pub fn as_str(self) -> &'static str {
        match self {
            LinkSource::Pr => "pr",
            LinkSource::Osm => "osm",
            LinkSource::OsmStreet => "osm_street",
        }
    }

    /// Query of the distinct street names of the source in the municipality `$1`
    fn names_sql(self) -> String {
        match self {
            LinkSource::Pr => format!(
                "SELECT street_name FROM {} WHERE municipality_code = $1",
                get_full_pr_street_names_view()
            ),
            LinkSource::Osm => format!(
                "SELECT DISTINCT street FROM {} WHERE municipality_code = $1 AND street IS NOT NULL",
                get_full_osm_addresses_table()
            ),
            LinkSource::OsmStreet => format!(
                "SELECT DISTINCT name FROM {} WHERE municipality_code = $1 AND name <> ''",
                get_full_osm_streets_table()
            ),
        }
    }

    /// Query of the addresses or streets (`source_id`, `street_name`, `geom` in EPSG:32198) of the municipality
    /// `$1` with the street names `$6`
    fn features_sql(self) -> String {
        match self {
            // The units of the municipality are read in one query: with the property registry of another server
            // (postgres_fdw), the municipality is sent to the remote server, while a join on the unnested ids of
            // the street names asks the remote server for each unit. The units of a street name are in its
            // municipality.
            LinkSource::Pr => format!(
                "WITH units AS MATERIALIZED ( \
                     SELECT id_provinc, geog FROM {} WHERE code_int = $1 AND geog IS NOT NULL \
                 ) \
                 SELECT DISTINCT p.id_provinc AS source_id, v.street_name, \
                 ST_Transform(p.geog::geometry, 32198) AS geom \
                 FROM {} v CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc) \
                 JOIN units p ON p.id_provinc = u.id_provinc \
                 WHERE v.municipality_code = $1 AND v.street_name = ANY($6)",
                get_full_property_registry_table(),
                get_full_pr_street_names_view()
            ),
            LinkSource::Osm => format!(
                "SELECT id::text AS source_id, street AS street_name, \
                 ST_Transform(geog::geometry, 32198) AS geom \
                 FROM {} WHERE municipality_code = $1 AND street = ANY($6) AND geog IS NOT NULL",
                get_full_osm_addresses_table()
            ),
            LinkSource::OsmStreet => format!(
                "SELECT osm_id AS source_id, name AS street_name, \
                 ST_Transform(geog::geometry, 32198) AS geom \
                 FROM {} WHERE municipality_code = $1 AND name = ANY($6) AND geog IS NOT NULL",
                get_full_osm_streets_table()
            ),
        }
    }
}

/// Source address or street that could not be linked automatically
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoubtfulLink {
    pub source: LinkSource,
    pub source_id: String,
    pub source_street_name: String,
    /// (combined street id, distance in meters), nearest first
    pub distances: Vec<(i32, f64)>,
}

/// Combined street the feature is linked to automatically, with its distance, `None` when doubtful
/// `distances`: (combined street id, distance in meters), nearest first
pub fn auto_link(distances: &[(i32, f64)]) -> Option<(i32, f64)> {
    let &(id, nearest) = distances.first()?;
    let far_enough = distances
        .get(1)
        .is_none_or(|&(_, second)| second > nearest && second >= MIN_DISTANCE_RATIO * nearest);
    (nearest <= MAX_AUTO_DISTANCE_METERS && far_enough).then_some((id, nearest))
}

/// Section an OSM street names in `official_name` or in the `official_name` of a side, with its distance, `None`
/// when it names no section or several, as a street with a section on each side does. The name decides before the
/// distance (see `auto_link`): where two sections meet, a street is on the RQRR geometry of both.
/// * `distances` - (combined street id, distance in meters) of the sections of the street
/// * `official_keys` - Matching keys (see `street_key`) of the official names of the OSM street
/// * `section_keys` - Matching key of the name, with its discriminator, of each section
pub fn official_name_link(
    distances: &[(i32, f64)],
    official_keys: &[String],
    section_keys: &HashMap<i32, String>,
) -> Option<(i32, f64)> {
    let mut named = distances.iter().filter(|(id, _)| {
        section_keys
            .get(id)
            .is_some_and(|key| official_keys.contains(key))
    });
    let link = named.next()?;
    named.next().is_none().then_some(*link)
}

/// Matching keys (see `street_key`) of the official names of the OSM streets of the municipality, by OSM id
async fn official_keys_by_osm_id(municipality_code: i32) -> Result<HashMap<String, Vec<String>>> {
    let rows = sqlx::query(&format!(
        "SELECT osm_id, ARRAY[official_name, official_name_left, official_name_right] AS official_names \
         FROM {} WHERE municipality_code = $1 \
         AND COALESCE(official_name, official_name_left, official_name_right) IS NOT NULL",
        get_full_osm_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| {
            let names: Vec<Option<String>> = row.get("official_names");
            let keys = names
                .iter()
                .flatten()
                .map(|name| street_key(name, municipality_code))
                .collect();
            (row.get("osm_id"), keys)
        })
        .collect())
}

/// Combined street of a street in sections, with its RQRR geometry
struct Section {
    id: i32,
    /// Name with its discriminator
    corrected: Option<String>,
    /// RQRR name, with its discriminator when the RQRR has one
    rqrr_name: String,
    /// RQRR road segments, when the discriminator is to propose to the RQRR
    segment_ids: Option<Vec<String>>,
}

/// Matching key (see `street_key`) of a RQRR name without its discriminator, which the key has last even when
/// the RQRR has it before the orientation, e.g. `Boulevard Dagenais (Fabreville) Ouest`
fn key_without_discriminator(rqrr_name: &str, municipality_code: i32) -> String {
    let key = street_key(rqrr_name, municipality_code);
    match key.split_once(" (") {
        Some((base, _)) => base.to_string(),
        None => key,
    }
}

/// Combined streets of the municipality in sections, by matching key of their name without discriminator
async fn sections_by_key(municipality_code: i32) -> Result<HashMap<String, Vec<Section>>> {
    let rows = sqlx::query(&format!(
        "SELECT id, corrected, rqrr_name, rqrr_segment_ids FROM {} \
         WHERE municipality_code = $1 AND rqrr_name IS NOT NULL AND NOT is_ignored AND NOT is_errored",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut by_key: HashMap<String, Vec<Section>> = HashMap::new();
    for row in rows {
        let section = Section {
            id: row.get("id"),
            corrected: row.get("corrected"),
            rqrr_name: row.get("rqrr_name"),
            segment_ids: row.get("rqrr_segment_ids"),
        };
        by_key
            .entry(key_without_discriminator(
                &section.rqrr_name,
                municipality_code,
            ))
            .or_default()
            .push(section);
    }
    by_key.retain(|_, sections| {
        sections.len() > 1
            && sections
                .iter()
                .any(|s| s.segment_ids.is_some() || s.rqrr_name.contains(" ("))
    });
    Ok(by_key)
}

/// Ids of the combined streets in sections of the municipality (see `sections_by_key`)
pub async fn get_section_ids(municipality_code: i32) -> Result<HashSet<i32>> {
    Ok(sections_by_key(municipality_code)
        .await?
        .into_values()
        .flatten()
        .map(|section| section.id)
        .collect())
}

/// Link the addresses and streets of all sources on the streets in sections of the municipality to the nearest
/// section. The manual links are kept.
/// Returns the addresses and streets that could not be linked automatically
pub async fn link_sources(municipality_code: i32) -> Result<Vec<DoubtfulLink>> {
    compute_links(municipality_code, &LinkSource::ALL, true).await
}

/// Link the OSM addresses and streets on the streets in sections of the municipality (see `link_sources`), once
/// they are downloaded again: their ids, names and official names may differ.
/// Returns the addresses and streets that could not be linked automatically
pub async fn link_osm_sources(municipality_code: i32) -> Result<Vec<DoubtfulLink>> {
    compute_links(
        municipality_code,
        &[LinkSource::Osm, LinkSource::OsmStreet],
        true,
    )
    .await
}

/// Addresses and streets of `source` on the streets in sections of the municipality that cannot be linked
/// automatically and were not linked by hand. Nothing is saved.
pub async fn get_doubtful_links(
    municipality_code: i32,
    source: LinkSource,
) -> Result<Vec<DoubtfulLink>> {
    let manual: Vec<(String, String)> = sqlx::query_as(&format!(
        "SELECT source_id, source_street_name FROM {} WHERE source = $1 AND method = 'manual'",
        get_full_combined_street_source_links_table()
    ))
    .bind(source.as_str())
    .fetch_all(&get_shared_pool().await)
    .await?;
    let mut doubtful = compute_links(municipality_code, &[source], false).await?;
    doubtful.retain(|link| {
        !manual
            .iter()
            .any(|(id, name)| *id == link.source_id && *name == link.source_street_name)
    });
    Ok(doubtful)
}

/// Distances of the addresses and streets of `sources` to the sections, saving the automatic links when `save`.
/// Returns the addresses and streets that cannot be linked automatically
async fn compute_links(
    municipality_code: i32,
    sources: &[LinkSource],
    save: bool,
) -> Result<Vec<DoubtfulLink>> {
    let pool = get_shared_pool().await;
    let sections = sections_by_key(municipality_code).await?;
    if sections.is_empty() {
        return Ok(Vec::new());
    }
    let mut doubtful = Vec::new();
    let pr_names_by_key = get_pr_names_by_key(municipality_code).await?;
    let section_keys: HashMap<i32, String> = sections
        .values()
        .flatten()
        .filter_map(|section| {
            let key = street_key(section.corrected.as_ref()?, municipality_code);
            Some((section.id, key))
        })
        .collect();
    for &source in sources {
        let official_keys = match source {
            LinkSource::OsmStreet => official_keys_by_osm_id(municipality_code).await?,
            _ => HashMap::new(),
        };
        let source_names: Vec<String> = sqlx::query(&source.names_sql())
            .bind(municipality_code)
            .fetch_all(&pool)
            .await?
            .iter()
            .map(|row| row.get(0))
            .collect();
        // Streets in sections with names in the source, each with these names
        let mut streets: Vec<(&[Section], Vec<&String>)> = Vec::new();
        for (key, sections) in &sections {
            // The property registry names follow the street validation matches
            let names: Vec<&String> = match source {
                LinkSource::Pr => pr_names_by_key.get(key).into_iter().flatten().collect(),
                _ => source_names
                    .iter()
                    .filter(|name| street_key(name, municipality_code) == *key)
                    .collect(),
            };
            if !names.is_empty() {
                streets.push((sections, names));
            }
        }
        for address in address_distances(source, municipality_code, &streets).await? {
            let named = official_keys
                .get(&address.source_id)
                .and_then(|keys| official_name_link(&address.distances, keys, &section_keys));
            match named.or_else(|| auto_link(&address.distances)) {
                Some((id, distance)) if save => save_auto_link(&address, id, distance).await?,
                Some(_) => {}
                None => doubtful.push(address),
            }
        }
    }
    Ok(doubtful)
}

/// Distances of the addresses or streets of `source` to each section of their street, for all the streets in
/// one query: the units of the property registry are then read once, not once per street
/// * `streets` - Sections of each street, with the names of the street in the source
async fn address_distances(
    source: LinkSource,
    municipality_code: i32,
    streets: &[(&[Section], Vec<&String>)],
) -> Result<Vec<DoubtfulLink>> {
    if streets.is_empty() {
        return Ok(Vec::new());
    }
    let (mut named_ids, mut names, mut segment_section_ids, mut segment_ids) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Street of each section and of each source name, as its index in `streets`
    let (mut section_ids, mut section_streets) = (Vec::new(), Vec::new());
    let (mut source_names, mut source_name_streets) = (Vec::new(), Vec::new());
    for (street, (sections, street_source_names)) in (0_i32..).zip(streets) {
        for section in *sections {
            section_ids.push(section.id);
            section_streets.push(street);
            match &section.segment_ids {
                Some(ids) => {
                    segment_section_ids.extend(std::iter::repeat_n(section.id, ids.len()));
                    segment_ids.extend(ids.iter().cloned());
                }
                None => {
                    named_ids.push(section.id);
                    names.push(section.rqrr_name.clone());
                }
            }
        }
        for name in street_source_names {
            source_names.push(*name);
            source_name_streets.push(street);
        }
    }
    // Distances in Québec Lambert (EPSG:32198), in meters
    let query = format!(
        r#"
        WITH segments AS (
            -- A road segment with the name of another section on its other side is the area on the side of
            -- this one: an address is then at no distance from the section of its side, and away from the other
            SELECT n.id, CASE
                WHEN l.is_named AND NOT r.is_named AND r.name = ANY($3)
                    THEN ST_Buffer(line.geom, {MAX_AUTO_DISTANCE_METERS}, 'side=left')
                WHEN r.is_named AND NOT l.is_named AND l.name = ANY($3)
                    THEN ST_Buffer(line.geom, {MAX_AUTO_DISTANCE_METERS}, 'side=right')
                ELSE line.geom END AS geom
            FROM unnest($2::int[], $3::text[]) AS n(id, name)
            JOIN {rqrr} s ON NOT {ended}
                AND ((s.municipality_code_gauche = $1 AND s.odonyme_recompose_normal_gauche = n.name)
                OR (s.municipality_code_droite = $1 AND s.odonyme_recompose_normal_droite = n.name))
                -- The road segments of this name attached to another section are not on the street
                AND s.identifiant_unique_reseau_routier <> ALL($5::text[])
            CROSS JOIN LATERAL (SELECT ST_Transform(s.geog::geometry, 32198) AS geom) AS line
            CROSS JOIN LATERAL (SELECT s.odonyme_recompose_normal_gauche AS name, COALESCE(
                s.municipality_code_gauche = $1 AND s.odonyme_recompose_normal_gauche = n.name, false) AS is_named) AS l
            CROSS JOIN LATERAL (SELECT s.odonyme_recompose_normal_droite AS name, COALESCE(
                s.municipality_code_droite = $1 AND s.odonyme_recompose_normal_droite = n.name, false) AS is_named) AS r
            UNION ALL
            SELECT s.id, ST_Transform(r.geog::geometry, 32198) FROM unnest($4::int[], $5::text[]) AS s(id, segment_id)
            JOIN {rqrr} r ON r.identifiant_unique_reseau_routier = s.segment_id
        ), sections AS (
            SELECT g.id, ST_Collect(g.geom) AS geom, t.street
            FROM segments g JOIN unnest($7::int[], $8::int[]) AS t(id, street) ON t.id = g.id
            GROUP BY g.id, t.street
        ), features AS MATERIALIZED ({features})
        SELECT f.source_id, f.street_name,
            array_agg(s.id ORDER BY ST_Distance(f.geom, s.geom)) AS ids,
            array_agg(ST_Distance(f.geom, s.geom) ORDER BY ST_Distance(f.geom, s.geom)) AS distances
        FROM features f
        JOIN unnest($6::text[], $9::int[]) AS n(name, street) ON n.name = f.street_name
        JOIN sections s ON s.street = n.street
        GROUP BY f.source_id, f.street_name, n.street
        "#,
        rqrr = get_full_rqrr_table(),
        ended = is_ended_sql("s.date_fin"),
        features = source.features_sql()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(&named_ids)
        .bind(&names)
        .bind(&segment_section_ids)
        .bind(&segment_ids)
        .bind(&source_names)
        .bind(&section_ids)
        .bind(&section_streets)
        .bind(&source_name_streets)
        .fetch_all(&get_shared_pool().await)
        .await?;
    Ok(rows
        .iter()
        .map(|row| {
            let ids: Vec<i32> = row.get("ids");
            let distances: Vec<f64> = row.get("distances");
            DoubtfulLink {
                source,
                source_id: row.get("source_id"),
                source_street_name: row.get("street_name"),
                distances: ids.into_iter().zip(distances).collect(),
            }
        })
        .collect())
}

/// Save an automatic link, unless the address or street was linked by hand
async fn save_auto_link(
    address: &DoubtfulLink,
    combined_street_id: i32,
    distance: f64,
) -> Result<()> {
    sqlx::query(&format!(
        r#"
        INSERT INTO {table} AS t
            (source, source_id, source_street_name, combined_street_id, distance_m, method)
        VALUES ($1, $2, $3, $4, $5, 'auto')
        ON CONFLICT (source, source_id, source_street_name) DO UPDATE
        SET combined_street_id = EXCLUDED.combined_street_id, distance_m = EXCLUDED.distance_m
        WHERE t.method = 'auto'
        "#,
        table = get_full_combined_street_source_links_table()
    ))
    .bind(address.source.as_str())
    .bind(&address.source_id)
    .bind(&address.source_street_name)
    .bind(combined_street_id)
    .bind(distance as f32)
    .execute(&get_shared_pool().await)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_without_discriminator() {
        let cases = [
            ("Chemin Boudreau", "chemin boudreau"),
            ("Chemin Boudreau (Fatima)", "chemin boudreau"),
            (
                "Boulevard Dagenais (Fabreville) Ouest",
                "boulevard dagenais ouest",
            ),
        ];
        for (rqrr_name, expected) in cases {
            assert_eq!(
                key_without_discriminator(rqrr_name, 65005),
                expected,
                "{rqrr_name}"
            );
        }
    }

    #[test]
    fn test_official_name_link() {
        let section_keys = HashMap::from([
            (1, "rue a (nord)".to_string()),
            (2, "rue a (sud)".to_string()),
        ]);
        let distances = [(1, 0.0), (2, 0.0)];
        /// (name, matching keys of the official names, expected link)
        type Case<'a> = (&'a str, Vec<&'a str>, Option<(i32, f64)>);
        let cases: Vec<Case> = vec![
            ("no official name", vec![], None),
            (
                "names the second section",
                vec!["rue a (sud)"],
                Some((2, 0.0)),
            ),
            ("names another street", vec!["rue b"], None),
            (
                "names a section on each side",
                vec!["rue a (nord)", "rue a (sud)"],
                None,
            ),
            (
                "names a section and another street",
                vec!["rue a (nord)", "rue b"],
                Some((1, 0.0)),
            ),
        ];
        for (name, official_keys, expected) in cases {
            let official_keys: Vec<String> =
                official_keys.iter().map(|key| key.to_string()).collect();
            assert_eq!(
                official_name_link(&distances, &official_keys, &section_keys),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn test_auto_link() {
        /// (name, (section id, distance) sorted by distance, expected automatic link)
        type Case<'a> = (&'a str, Vec<(i32, f64)>, Option<(i32, f64)>);
        let cases: Vec<Case> = vec![
            ("no section", vec![], None),
            ("single near section", vec![(1, 50.0)], Some((1, 50.0))),
            ("single section too far", vec![(1, 250.0)], None),
            (
                "second far enough",
                vec![(1, 10.0), (2, 20.0)],
                Some((1, 10.0)),
            ),
            ("second too near", vec![(1, 10.0), (2, 19.0)], None),
            ("both on the street", vec![(1, 0.0), (2, 0.0)], None),
            (
                "on the street, second away",
                vec![(1, 0.0), (2, 5.0)],
                Some((1, 0.0)),
            ),
            ("nearest too far", vec![(1, 300.0), (2, 5000.0)], None),
        ];
        for (name, distances, expected) in cases {
            assert_eq!(auto_link(&distances), expected, "{name}");
        }
    }
}
