//! RQRR road segments and OSM streets that differ between the two sources: a segment or a street
//! matches when it lies entirely within `ENDPOINT_GAP_TOLERANCE_METERS` of the streets with the same
//! name in the other source. A different name, a missing street or a street longer in one source
//! (see `osm_endpoint_gaps`) all make it differ. The names must also be spelled exactly the same, e.g.
//! the case of the determinant: `De Lorimier` for a person, `du Moulin` for a place. The ignored road
//! segments and streets (see `ignored_differences`) never differ, except the OSM streets near a RQRR
//! road segment of the same name with a discriminator: a missing `official_name` cannot be ignored. Nor
//! does an OSM street lying entirely within the tolerance of the RQRR road segments reported for having
//! the name of another street (`other_street` report): the error is in the RQRR. Nor does a road segment
//! or a street within `DECIDED_NEIGHBOUR_METERS` of an ignored or reported one of the same street, in either
//! source: e.g. the OSM streets of a reconfigured intersection, once its RQRR road segments are reported for
//! their geometry. A RQRR side naming a
//! place (see `is_place_name`) is compared with the OSM places instead: it matches when an OSM place of
//! the same name lies within the tolerance, e.g. the island containing it.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use tokio::sync::Mutex;

use super::connection::get_full_road_segments_table;
use super::ignored_differences::{get_full_ignored_table, ignored_ids_sql, source_table};
use super::osm_endpoint_gaps::{ensure_osm_geometries, street_key, ENDPOINT_GAP_TOLERANCE_METERS};
use super::osm_mismatch_reason::{selected_street_names, StreetSource};
use super::queries::{is_excluded_sql, is_place_name, is_virtual_sql, osm_compared_name_sql};
use super::reported_differences::{get_full_reported_table, other_street_ids_sql};
use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{get_full_places_table, get_full_streets_table};
use crate::db::openstreetmap::named_streets::compared_streets_sql;

/// Distance, in meters, within which a RQRR road segment or an OSM street no longer differs once another one of
/// the same street is ignored or reported: the decision covers the pieces of the same difference around it.
/// Chosen by us: the reconfigured intersections seen in Laval are smaller.
const DECIDED_NEIGHBOUR_METERS: f64 = 100.0;

/// Ids of the RQRR road segments and of the OSM streets of a municipality differing from the other source
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OsmMismatches {
    /// RQRR road segments with a named side in the municipality that differs from OSM
    pub rqrr_ids: Vec<i32>,
    /// OSM streets of the municipality that differ from RQRR
    pub osm_ids: Vec<i32>,
    /// Key (see `street_key`) of the RQRR street whose discriminator the OSM street misses, by OSM street: the
    /// one with a discriminator nearest in the order of the keys, when several are near it
    #[serde(skip)]
    pub discriminated_key_by_osm_id: HashMap<i32, String>,
}

/// RQRR road segments and OSM streets of the municipality differing from the other source.
///
/// The names are compared by their key (see `street_key`), RQRR discriminator included, with the OSM
/// `official_name` when present, otherwise `name`, of each side (see `compared_streets_sql`): the OSM `name` has no discriminator, so the streets with
/// a discriminator in RQRR differ until their `official_name` is added to OSM (see Methodology-StreetNames.md). The geometries are compared in Québec Lambert (EPSG:32198), in meters.
///
/// A difference is one of the street, whichever source shows it: the road segments and OSM streets of the same
/// name within the tolerance of a differing one of the other source differ too, e.g. the RQRR road segments
/// of a street rebuilt elsewhere, which lie along its OSM street drawn as it is now. They are the ones to
/// correct as often as the differing one, and a decision on either one ends the difference of both (see
/// `DECIDED_NEIGHBOUR_METERS`).
pub async fn get_osm_mismatches(municipality_code: i32) -> Result<OsmMismatches> {
    compare(&KeyedLines::new(municipality_code).await?).await
}

/// Lines differing from the other source (see `get_osm_mismatches`)
async fn compare(lines: &KeyedLines) -> Result<OsmMismatches> {
    let query = format!(
        r#"
        {cte}, corridors AS (
            SELECT source, key, ST_Buffer(ST_Union(geom), $5) AS area, array_agg(DISTINCT name) AS names
            FROM lines WHERE key IS NOT NULL
            GROUP BY source, key
        ), decided AS MATERIALIZED (
            -- Few lines: found once, not for each line compared with them
            SELECT key, geom FROM lines
            WHERE key IS NOT NULL AND ((source = 'rqrr' AND id IN ({ignored_rqrr}))
                OR (source = 'osm' AND id IN ({ignored_osm})))
        ), differing AS MATERIALIZED (
        SELECT DISTINCT l.source, l.id, l.key, l.is_place, l.geom,
            CASE WHEN l.source = 'osm' THEN ({discriminated_key}) END AS discriminated_key
        FROM lines l
        -- Two NOT EXISTS, each for its kind of line, so that each one stays an anti-join
        WHERE NOT EXISTS (
            SELECT 1 FROM corridors c
            WHERE NOT l.is_place AND c.source <> l.source AND c.key = l.key AND l.name = ANY(c.names)
                AND ST_Covers(c.area, l.geom)
        ) AND NOT EXISTS (
            SELECT 1 FROM {places} p
            WHERE l.is_place AND l.name IN (p.name, p.official_name)
                AND ST_DWithin(p.geog, ST_Transform(l.geom, 4326)::geography, $5)
        ) AND NOT (l.source = 'rqrr' AND l.id IN ({ignored_rqrr}))
            AND NOT (l.source = 'osm' AND l.id IN ({ignored_osm}) AND NOT {misses_discriminator})
            AND NOT (EXISTS (
                SELECT 1 FROM decided
                WHERE decided.key = l.key AND ST_DWithin(decided.geom, l.geom, {DECIDED_NEIGHBOUR_METERS})
            ) AND NOT (l.source = 'osm' AND {misses_discriminator}))
            -- Without such a segment in the municipality, the union is NULL: false, not NULL, for the street to differ
            AND NOT (l.source = 'osm' AND COALESCE(ST_Covers((
                SELECT ST_Buffer(ST_Union(ST_Transform(renamed.geog::geometry, 32198)), $5) FROM sides renamed
                WHERE renamed.id IN ({other_street_rqrr})
            ), l.geom), false))
        )
        SELECT source, id, discriminated_key FROM differing
        UNION
        SELECT l.source, l.id, NULL FROM lines l
        WHERE NOT l.is_place AND EXISTS (
            SELECT 1 FROM differing d
            WHERE NOT d.is_place AND d.source <> l.source AND d.key = l.key AND ST_DWithin(d.geom, l.geom, $5)
        ) AND NOT EXISTS (SELECT 1 FROM differing d WHERE d.source = l.source AND d.id = l.id)
            AND NOT (l.source = 'rqrr' AND l.id IN ({ignored_rqrr}))
            AND NOT (l.source = 'osm' AND l.id IN ({ignored_osm}))
        ORDER BY source, id
        "#,
        cte = lines.cte,
        // An OSM street near a RQRR road segment of the same name with a discriminator misses its `official_name`
        misses_discriminator = "EXISTS (SELECT 1 FROM lines r WHERE r.source = 'rqrr' \
            AND r.key LIKE l.key || ' (%' AND ST_DWithin(r.geom, l.geom, $5))",
        discriminated_key = "SELECT MIN(r.key) FROM lines r WHERE r.source = 'rqrr' \
            AND r.key LIKE l.key || ' (%' AND ST_DWithin(r.geom, l.geom, $5)",
        ignored_rqrr = ignored_ids_sql(StreetSource::Rqrr),
        ignored_osm = ignored_ids_sql(StreetSource::Osm),
        other_street_rqrr = other_street_ids_sql(),
        places = get_full_places_table(),
    );
    let rows = lines.fetch(&query).await?;
    let mut mismatches = OsmMismatches::default();
    for row in rows {
        let id: i32 = row.get("id");
        match row.get::<&str, _>("source") {
            "rqrr" => mismatches.rqrr_ids.push(id),
            _ => {
                mismatches.osm_ids.push(id);
                if let Some(key) = row.get::<Option<String>, _>("discriminated_key") {
                    mismatches.discriminated_key_by_osm_id.insert(id, key);
                }
            }
        }
    }
    Ok(mismatches)
}

/// Whether the OSM street lies entirely within `ENDPOINT_GAP_TOLERANCE_METERS` of the RQRR road segments
/// reported for having the name of another street (see `other_street_ids_sql`): it does not differ from
/// the RQRR (see `get_osm_mismatches`)
pub async fn is_along_other_street_segments(osm_street_id: i32) -> Result<bool> {
    let covered: Option<bool> = sqlx::query_scalar(&format!(
        "SELECT ST_Covers(ST_Buffer(ST_Union(ST_Transform(s.geog::geometry, 32198)), $2), \
             ST_Transform(o.geog::geometry, 32198)) \
         FROM {osm} o JOIN {rqrr} s ON ST_DWithin(s.geog, o.geog, $2) \
         WHERE o.id = $1 AND s.id IN ({}) GROUP BY o.id",
        other_street_ids_sql(),
        osm = get_full_streets_table(),
        rqrr = get_full_road_segments_table(),
    ))
    .bind(osm_street_id)
    .bind(ENDPOINT_GAP_TOLERANCE_METERS)
    .fetch_optional(&get_shared_pool().await)
    .await?
    .flatten();
    Ok(covered.unwrap_or(false))
}

/// Names of the RQRR road segment (those of its sides) or of the OSM street within `DECIDED_NEIGHBOUR_METERS`
/// of an ignored or reported road segment or street of the same street (the same key, see `street_key`) and
/// municipality, in either source: by these names, it does not differ from the other source (see
/// `get_osm_mismatches`). A road segment still differs by the name of its other side.
pub async fn get_names_near_decided_street(
    source: StreetSource,
    id: i32,
) -> Result<HashSet<String>> {
    let (_, table, _) = source_table(source);
    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name, s.municipality_code_{side} AS code FROM {} s, selected \
             WHERE s.id IN ({}) AND NOT {} AND ST_DWithin(s.geog, selected.geog, $2)",
            osm_compared_name_sql(side),
            get_full_road_segments_table(),
            ignored_ids_sql(StreetSource::Rqrr),
            is_excluded_sql(side)
        )
    };
    let decided: Vec<(Option<String>, Option<i32>)> = sqlx::query_as(&format!(
        "WITH selected AS (SELECT geog FROM {table} WHERE id = $1) \
         {} UNION {} UNION \
         SELECT s.compared_name, s.municipality_code FROM {} s, selected \
         WHERE s.id IN ({}) AND ST_DWithin(s.geog, selected.geog, $2)",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        compared_streets_sql(),
        ignored_ids_sql(StreetSource::Osm)
    ))
    .bind(id)
    .bind(DECIDED_NEIGHBOUR_METERS)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let decided_keys: HashSet<(i32, String)> = decided
        .into_iter()
        .filter_map(|(name, code)| Some((code?, street_key(&name?, code?))))
        .collect();
    Ok(selected_street_names(source, id)
        .await?
        .into_iter()
        .filter(|(name, code)| decided_keys.contains(&(*code, street_key(name, *code))))
        .map(|(name, _)| name)
        .collect())
}

/// Keys (see `street_key`) of the RQRR streets of the municipality with a discriminator having an OSM
/// street named without it within `ENDPOINT_GAP_TOLERANCE_METERS`: the OSM street may be the same street
/// missing its `official_name`, unlike an OSM street of this name elsewhere, e.g. a usual name kept
pub async fn get_keys_with_near_osm_base(municipality_code: i32) -> Result<HashSet<String>> {
    let lines = KeyedLines::new(municipality_code).await?;
    // The key of an OSM street named without the discriminator is the RQRR key before its " (discriminator)"
    let query = format!(
        "{} SELECT DISTINCT r.key FROM lines r JOIN lines o \
         ON o.source = 'osm' AND o.key = split_part(r.key, ' (', 1) AND ST_DWithin(r.geom, o.geom, $5) \
         WHERE r.source = 'rqrr' AND r.key LIKE '% (%'",
        lines.cte
    );
    Ok(lines
        .fetch(&query)
        .await?
        .iter()
        .map(|row| row.get("key"))
        .collect())
}

/// `lines` CTE of the RQRR road segment sides and OSM streets of a municipality, with their name and its
/// key (see `street_key`, computed in Rust), whether it names a place (a RQRR virtual segment side, see
/// `is_place_name`) and their geometry in Québec Lambert (EPSG:32198), in meters. The queries using it
/// bind the municipality code ($1), the keys ($2 to $4), the tolerance ($5), the place names ($6) and the
/// only keys whose lines are read ($7, all of them when NULL). `version` changes with the row of the line.
/// The RQRR sides are materialized (`sides`) before their join to the keys: their name is a subquery (see
/// `osm_compared_name_sql`), which the planner otherwise compares with every key for each side.
struct KeyedLines {
    municipality_code: i32,
    cte: String,
    sources: Vec<String>,
    names: Vec<String>,
    keys: Vec<String>,
    /// Whether each name of `names` names a place when on a virtual segment
    places: Vec<bool>,
    /// Keys whose lines are read, all of them when `None`
    only_keys: Option<Vec<String>>,
}

impl KeyedLines {
    async fn new(municipality_code: i32) -> Result<Self> {
        ensure_osm_geometries(municipality_code).await?;
        let pool = get_shared_pool().await;
        let rqrr_side = |side: &str| {
            format!(
                "SELECT id, {} AS name, {} AS is_virtual, geog, xmin::text AS version FROM {} \
                 WHERE municipality_code_{side} = $1 AND NOT {}",
                osm_compared_name_sql(side),
                is_virtual_sql(),
                get_full_road_segments_table(),
                is_excluded_sql(side)
            )
        };
        let (gauche, droite, osm) = (
            rqrr_side("gauche"),
            rqrr_side("droite"),
            compared_streets_sql(),
        );

        let names_query = format!(
            "SELECT 'rqrr', name FROM ({gauche} UNION ALL {droite}) AS sides \
             UNION SELECT 'osm', compared_name FROM {osm} AS o WHERE municipality_code = $1"
        );
        let names: BTreeSet<(String, String)> = sqlx::query(&names_query)
            .bind(municipality_code)
            .fetch_all(&pool)
            .await?
            .iter()
            .filter_map(|row| Some((row.get(0), row.get::<Option<String>, _>(1)?)))
            .collect();
        let (mut sources, mut source_names, mut keys, mut places) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (source, name) in names {
            keys.push(street_key(&name, municipality_code));
            places.push(source == "rqrr" && is_place_name(&name, municipality_code));
            sources.push(source);
            source_names.push(name);
        }

        let cte = format!(
            r#"
        WITH keys AS (
            SELECT * FROM unnest($2::text[], $3::text[], $4::text[], $6::bool[])
                AS k(source, name, key, is_place)
        ), sides AS MATERIALIZED (
            {gauche} UNION ALL {droite}
        ), lines AS (
            SELECT 'rqrr' AS source, s.id, s.name, k.key, s.is_virtual AND COALESCE(k.is_place, false) AS is_place,
                ST_Transform(s.geog::geometry, 32198) AS geom, s.version
            FROM sides AS s
            LEFT JOIN keys k ON k.source = 'rqrr' AND k.name = s.name
            WHERE $7::text[] IS NULL OR k.key = ANY($7)
            UNION ALL
            SELECT 'osm', o.id, o.compared_name, k.key, false,
                ST_Transform(o.geog::geometry, 32198), o.version
            FROM {osm} o
            LEFT JOIN keys k ON k.source = 'osm' AND k.name = o.compared_name
            WHERE o.municipality_code = $1 AND ($7::text[] IS NULL OR k.key = ANY($7))
        )"#
        );
        Ok(Self {
            municipality_code,
            cte,
            sources,
            names: source_names,
            keys,
            places,
            only_keys: None,
        })
    }

    /// The same lines, of the streets with one of the keys only
    fn only(&self, keys: Vec<String>) -> Self {
        Self {
            municipality_code: self.municipality_code,
            cte: self.cte.clone(),
            sources: self.sources.clone(),
            names: self.names.clone(),
            keys: self.keys.clone(),
            places: self.places.clone(),
            only_keys: Some(keys),
        }
    }

    /// Fingerprint of the lines of each key: it changes when a line of the street is added, changed or
    /// removed, and when the difference of one of them is ignored or reported, or no longer (see
    /// `ignored_ids_sql`)
    async fn get_fingerprints(&self) -> Result<HashMap<String, String>> {
        let query = format!(
            "{} SELECT key, md5(string_agg(concat_ws(':', source, id, version, decided), ',' \
                 ORDER BY source, id, version)) AS fingerprint \
             FROM (SELECT l.*, (l.source = 'rqrr' AND l.id IN ({})) OR (l.source = 'osm' AND l.id IN ({})) \
                 AS decided FROM lines l WHERE l.key IS NOT NULL) AS l GROUP BY key",
            self.cte,
            ignored_ids_sql(StreetSource::Rqrr),
            ignored_ids_sql(StreetSource::Osm)
        );
        Ok(self
            .fetch(&query)
            .await?
            .iter()
            .map(|row| (row.get("key"), row.get("fingerprint")))
            .collect())
    }

    /// Keys of the names of both sides of the RQRR road segments of the lines, sorted: a road segment
    /// differing by one of its names is a differing street of each of them (see `compare_streets`)
    async fn get_segment_keys(&self) -> Result<Vec<String>> {
        let query = format!(
            "{} SELECT DISTINCT k.key FROM lines l JOIN sides s ON s.id = l.id \
             JOIN keys k ON k.source = 'rqrr' AND k.name = s.name WHERE l.source = 'rqrr' ORDER BY k.key",
            self.cte
        );
        Ok(self
            .fetch(&query)
            .await?
            .iter()
            .map(|row| row.get("key"))
            .collect())
    }

    async fn fetch(&self, query: &str) -> Result<Vec<sqlx::postgres::PgRow>> {
        let pool = get_shared_pool().await;
        Ok(sqlx::query(query)
            .bind(self.municipality_code)
            .bind(&self.sources)
            .bind(&self.names)
            .bind(&self.keys)
            .bind(ENDPOINT_GAP_TOLERANCE_METERS)
            .bind(&self.places)
            .bind(&self.only_keys)
            .fetch_all(&pool)
            .await?)
    }
}

/// RQRR road segment or OSM street differing from the other source, with the key of its name
#[derive(Debug, Clone, Serialize)]
pub struct MismatchedStreet {
    /// `rqrr` or `osm`
    pub source: String,
    pub id: i32,
    /// Matching key of its name (see `street_key`)
    #[serde(skip)]
    pub key: String,
    /// For an OSM street missing the discriminator of a RQRR street near it (its `official_name` is to add in
    /// OSM), the key of this RQRR street
    #[serde(skip)]
    pub discriminated_key: Option<String>,
    /// Extent: `[west, south, east, north]` in WGS84
    pub bounds: [f64; 4],
}

/// Last comparison of a municipality, with the fingerprints of what it read
struct Comparison {
    /// See `get_sources_fingerprint`
    sources: String,
    /// See `get_shared_fingerprint`
    shared: String,
    /// See `KeyedLines::get_fingerprints`
    by_key: HashMap<String, String>,
    streets: Vec<MismatchedStreet>,
}

/// Last comparison of each municipality. Each municipality has its own lock: the requests asking for the
/// same comparison at the same time, e.g. the map, the lists and the session of a municipality just
/// selected, wait for a single one.
type Comparisons = HashMap<i32, Arc<Mutex<Option<Comparison>>>>;
static COMPARISONS: LazyLock<std::sync::Mutex<Comparisons>> = LazyLock::new(Default::default);

/// Fingerprint of all the rows the comparison of the municipality reads (see `get_osm_mismatches`): it changes
/// when one of them is added, changed or removed, by this server or by an import. For each table, the number
/// of rows and the sum of the transaction ids that wrote them (`xmin`), which only grows with a change: the RQRR
/// road segments and OSM streets of the municipality, its combined streets (the names of the sections and the
/// corrected spellings are compared), the OSM places and the ignored and reported differences, both small
/// and not all tied to a municipality. With the date: the ended road segments are left out.
async fn get_sources_fingerprint(municipality_code: i32) -> Result<String> {
    let rows = |table: String, filter: &str| {
        format!(
            "(SELECT COUNT(*) || ':' || COALESCE(SUM(xmin::text::bigint), 0) FROM {table} {filter})"
        )
    };
    let query = format!(
        "SELECT concat_ws('|', {}, {}, {}, {}, {}, {}, CURRENT_DATE)",
        rows(
            get_full_road_segments_table(),
            "WHERE municipality_code_gauche = $1 OR municipality_code_droite = $1"
        ),
        rows(get_full_streets_table(), "WHERE municipality_code = $1"),
        rows(
            get_full_combined_streets_table(),
            "WHERE municipality_code = $1"
        ),
        rows(get_full_places_table(), ""),
        rows(get_full_ignored_table(), ""),
        rows(get_full_reported_table(), ""),
    );
    Ok(sqlx::query_scalar(&query)
        .bind(municipality_code)
        .fetch_one(&get_shared_pool().await)
        .await?)
}

/// Fingerprint of what the comparison of any street of the municipality can read: the OSM places, and the
/// RQRR road segments reported for having the name of another street (see `other_street_ids_sql`), along
/// which an OSM street of any name does not differ. The places are compared by what the comparison reads of
/// them, not by their rows: an OSM download writes those within its bounds again, mostly unchanged, and every
/// street of the municipality would be compared again after each one.
async fn get_shared_fingerprint() -> Result<String> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT concat_ws('|', (SELECT md5(COALESCE(string_agg(concat_ws(':', osm_id, name, official_name, \
             md5(ST_AsBinary(geog))), ',' ORDER BY osm_id), '')) FROM {}), \
         (SELECT md5(COALESCE(string_agg(id::text, ',' ORDER BY id), '')) FROM ({}) AS other_street))",
        get_full_places_table(),
        other_street_ids_sql()
    ))
    .fetch_one(&get_shared_pool().await)
    .await?)
}

/// Keys of `keys` compared together: a street, the streets of the same name with a discriminator and the
/// one without, since an OSM street differs by the RQRR streets with a discriminator near it (see
/// `get_osm_mismatches`)
fn get_related_keys<'a>(
    keys: impl Iterator<Item = &'a String>,
    changed: &HashSet<&String>,
) -> Vec<String> {
    fn base(key: &str) -> &str {
        key.split(" (").next().unwrap_or(key)
    }
    let changed_bases: HashSet<&str> = changed.iter().map(|key| base(key)).collect();
    let related: BTreeSet<&String> = keys
        .filter(|key| changed_bases.contains(base(key)))
        .collect();
    related.into_iter().cloned().collect()
}

/// RQRR road segments and OSM streets of the municipality differing from the other source (see
/// `get_osm_mismatches`), once per name of a segment side, sorted by source and id. The comparison, long in a
/// large municipality, is made again only when what it reads changed (see `get_sources_fingerprint`), and
/// then only for the streets whose lines or decisions changed (see `KeyedLines::get_fingerprints`), unless
/// what all the streets read changed (see `get_shared_fingerprint`): the others keep their last comparison.
pub async fn get_osm_mismatched_streets(municipality_code: i32) -> Result<Vec<MismatchedStreet>> {
    let comparison = COMPARISONS
        .lock()
        .expect("Comparisons lock")
        .entry(municipality_code)
        .or_default()
        .clone();
    let mut comparison = comparison.lock().await;
    let sources = get_sources_fingerprint(municipality_code).await?;
    if let Some(last) = comparison.as_ref().filter(|last| last.sources == sources) {
        return Ok(last.streets.clone());
    }
    let lines = KeyedLines::new(municipality_code).await?;
    let shared = get_shared_fingerprint().await?;
    let by_key = lines.get_fingerprints().await?;
    let mut streets = match comparison.as_ref().filter(|last| last.shared == shared) {
        Some(last) => {
            let changed: HashSet<&String> = last
                .by_key
                .keys()
                .chain(by_key.keys())
                .filter(|key| last.by_key.get(*key) != by_key.get(*key))
                .collect();
            let related = get_related_keys(last.by_key.keys().chain(by_key.keys()), &changed);
            if related.is_empty() {
                last.streets.clone()
            } else {
                compare_changed_streets(&lines, related, last.streets.clone()).await?
            }
        }
        None => compare_streets(&lines).await?,
    };
    streets.sort_by(|a, b| (&a.source, a.id, &a.key).cmp(&(&b.source, b.id, &b.key)));
    *comparison = Some(Comparison {
        sources,
        shared,
        by_key,
        streets: streets.clone(),
    });
    Ok(streets)
}

/// Differing `streets` of the last comparison, with those of the streets with one of the `changed` keys, and of
/// the streets having the name of the other side of one of their RQRR road segments, compared again
async fn compare_changed_streets(
    lines: &KeyedLines,
    changed: Vec<String>,
    mut streets: Vec<MismatchedStreet>,
) -> Result<Vec<MismatchedStreet>> {
    let mut keys = lines.only(changed.clone()).get_segment_keys().await?;
    keys.extend(changed);
    keys.sort_unstable();
    keys.dedup();
    let is_compared = |street: &MismatchedStreet| keys.binary_search(&street.key).is_ok();
    streets.retain(|street| !is_compared(street));
    // A road segment of these streets is also a differing street of the name of its other side, compared
    // only when it is one of them
    let compared = compare_streets(&lines.only(keys.clone())).await?;
    streets.extend(compared.into_iter().filter(is_compared));
    Ok(streets)
}

/// Comparison of `get_osm_mismatched_streets`, for the streets of `lines`
async fn compare_streets(lines: &KeyedLines) -> Result<Vec<MismatchedStreet>> {
    let municipality_code = lines.municipality_code;
    let mismatches = compare(lines).await?;
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr' AS source, id, {} AS name, geog FROM {} \
             WHERE id IN (SELECT unnest($1::int[])) AND municipality_code_{side} = $3 AND NOT {}",
            osm_compared_name_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    let query = format!(
        "SELECT source, id, name, ST_XMin(g) AS west, ST_YMin(g) AS south, ST_XMax(g) AS east, \
         ST_YMax(g) AS north \
         FROM (SELECT DISTINCT source, id, name, geog::geometry AS g FROM ({} UNION ALL {} \
         UNION ALL SELECT 'osm', id, compared_name, geog FROM {} AS o WHERE id IN (SELECT unnest($2::int[]))) AS s) AS s",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        compared_streets_sql()
    );
    let rows = sqlx::query(&query)
        .bind(&mismatches.rqrr_ids)
        .bind(&mismatches.osm_ids)
        .bind(municipality_code)
        .fetch_all(&get_shared_pool().await)
        .await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let source: String = row.get("source");
            let id: i32 = row.get("id");
            Some(MismatchedStreet {
                discriminated_key: (source == "osm")
                    .then(|| mismatches.discriminated_key_by_osm_id.get(&id).cloned())
                    .flatten(),
                source,
                id,
                key: street_key(&row.get::<Option<String>, _>("name")?, municipality_code),
                bounds: [
                    row.get("west"),
                    row.get("south"),
                    row.get("east"),
                    row.get("north"),
                ],
            })
        })
        .collect())
}

/// Matching keys (see `street_key`) of the street names of the municipality having a RQRR road segment
/// or an OSM street that differs from the other source (see `get_osm_mismatches`)
pub async fn get_osm_mismatched_keys(municipality_code: i32) -> Result<HashSet<String>> {
    Ok(get_osm_mismatched_streets(municipality_code)
        .await?
        .into_iter()
        .map(|street| street.key)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_related_keys() {
        let keys: Vec<String> = ["rue a", "rue a (nord)", "rue a (sud)", "rue ab", "rue b"]
            .map(str::to_string)
            .to_vec();
        // (changed keys, keys compared together)
        let cases: [(&[&str], &[&str]); 5] = [
            (&[], &[]),
            (&["rue b"], &["rue b"]),
            (&["rue a"], &["rue a", "rue a (nord)", "rue a (sud)"]),
            (&["rue a (sud)"], &["rue a", "rue a (nord)", "rue a (sud)"]),
            (&["rue ab", "rue c"], &["rue ab"]),
        ];
        for (changed, expected) in cases {
            let changed: Vec<String> = changed.iter().map(|key| key.to_string()).collect();
            let related = get_related_keys(keys.iter(), &changed.iter().collect());
            assert_eq!(related, expected, "{changed:?}");
        }
    }
}
