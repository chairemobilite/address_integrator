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
/// `official_name` when present, otherwise `name`: the OSM `name` has no discriminator, so the streets with
/// a discriminator in RQRR differ until their `official_name` is added to OSM (see Methodology-StreetNames.md). The geometries are compared in Québec Lambert (EPSG:32198), in meters.
pub async fn get_osm_mismatches(municipality_code: i32) -> Result<OsmMismatches> {
    let lines = KeyedLines::new(municipality_code).await?;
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
        )
        SELECT DISTINCT l.source, l.id, CASE WHEN l.source = 'osm' THEN ({discriminated_key}) END AS discriminated_key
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
                SELECT ST_Buffer(ST_Union(renamed.geom), $5) FROM lines renamed
                WHERE renamed.source = 'rqrr' AND renamed.id IN ({other_street_rqrr})
            ), l.geom), false))
        ORDER BY l.source, l.id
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
         SELECT COALESCE(s.official_name, s.name), s.municipality_code FROM {} s, selected \
         WHERE s.id IN ({}) AND ST_DWithin(s.geog, selected.geog, $2)",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table(),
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
/// bind the municipality code ($1), the keys ($2 to $4), the tolerance ($5) and the place names ($6).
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
}

impl KeyedLines {
    async fn new(municipality_code: i32) -> Result<Self> {
        ensure_osm_geometries(municipality_code).await?;
        let pool = get_shared_pool().await;
        let rqrr_side = |side: &str| {
            format!(
                "SELECT id, {} AS name, {} AS is_virtual, geog FROM {} \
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
            get_full_streets_table(),
        );

        let names_query = format!(
            "SELECT 'rqrr', name FROM ({gauche} UNION ALL {droite}) AS sides \
             UNION SELECT 'osm', COALESCE(official_name, name) FROM {osm} WHERE municipality_code = $1"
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
                ST_Transform(s.geog::geometry, 32198) AS geom
            FROM sides AS s
            LEFT JOIN keys k ON k.source = 'rqrr' AND k.name = s.name
            UNION ALL
            SELECT 'osm', o.id, COALESCE(o.official_name, o.name), k.key, false,
                ST_Transform(o.geog::geometry, 32198)
            FROM {osm} o
            LEFT JOIN keys k ON k.source = 'osm' AND k.name = COALESCE(o.official_name, o.name)
            WHERE o.municipality_code = $1
        )"#
        );
        Ok(Self {
            municipality_code,
            cte,
            sources,
            names: source_names,
            keys,
            places,
        })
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

/// Last comparison of each municipality, with the fingerprint of what it read (see `get_sources_fingerprint`).
/// Each municipality has its own lock: the requests asking for the same comparison at the same time, e.g. the
/// map, the lists and the session of a municipality just selected, wait for a single one.
type Comparison = Option<(String, Vec<MismatchedStreet>)>;
static COMPARISONS: LazyLock<std::sync::Mutex<HashMap<i32, Arc<Mutex<Comparison>>>>> =
    LazyLock::new(Default::default);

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

/// RQRR road segments and OSM streets of the municipality differing from the other source (see
/// `get_osm_mismatches`), once per name of a segment side. The comparison, long in a large municipality, is
/// made again only when what it reads changed (see `get_sources_fingerprint`): otherwise the last one is given.
pub async fn get_osm_mismatched_streets(municipality_code: i32) -> Result<Vec<MismatchedStreet>> {
    let comparison = COMPARISONS
        .lock()
        .expect("Comparisons lock")
        .entry(municipality_code)
        .or_default()
        .clone();
    let mut comparison = comparison.lock().await;
    let fingerprint = get_sources_fingerprint(municipality_code).await?;
    if let Some((_, streets)) = comparison
        .as_ref()
        .filter(|(compared, _)| *compared == fingerprint)
    {
        return Ok(streets.clone());
    }
    let streets = compare_streets(municipality_code).await?;
    *comparison = Some((fingerprint, streets.clone()));
    Ok(streets)
}

/// Comparison of `get_osm_mismatched_streets`
async fn compare_streets(municipality_code: i32) -> Result<Vec<MismatchedStreet>> {
    let mismatches = get_osm_mismatches(municipality_code).await?;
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
         UNION ALL SELECT 'osm', id, COALESCE(official_name, name), geog FROM {} WHERE id IN (SELECT unnest($2::int[]))) AS s) AS s",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table()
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
