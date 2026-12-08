//! Street ends that differ between RQRR and OSM: a street whose ends are not at the same place in both
//! sources is longer or shorter in one of them, or split differently, and must be checked manually or
//! corrected in OSM. Comparing the ends rather than buffers tolerates the alignment differences of a
//! few meters between the two sources.

use anyhow::Result;
use serde::Serialize;
use sqlx::Row;
use std::collections::HashSet;

use super::connection::get_full_road_segments_table;
use super::ignored_differences::ignored_ids_sql;
use super::osm_mismatch_reason::StreetSource;
use super::queries::{is_excluded_sql, name_without_discriminator_sql};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table;
use crate::utils::street_names::{normalize_street_name, parse_street};

/// Below this distance, in meters, the ends of a street in both sources are considered the same
pub const ENDPOINT_GAP_TOLERANCE_METERS: f64 = 20.0;
/// Beyond this distance, in meters, the nearest end of the same street in the other source is usually
/// not the matching end, so the gap points to the closest point of that street instead
const NEAREST_END_MAX_METERS: f64 = 50.0;

/// An end of a street in one source without an end of the same street within the tolerance in the
/// other source
#[derive(Debug, Serialize)]
pub struct EndpointGap {
    /// `rqrr` or `osm`: the source of `end`
    source: String,
    /// Street name in that source, without the RQRR discriminator
    name: String,
    /// `[lon, lat]` of the end
    pub end: [f64; 2],
    /// `[lon, lat]` of the nearest end of the same street in the other source, or of the closest point
    /// of that street when this end is farther than `NEAREST_END_MAX_METERS`
    pub other_point: [f64; 2],
    /// Distance from `end` to the nearest end of the same street in the other source
    pub distance_meters: f64,
    /// Name, in the other source, of the street closest to `end` within the tolerance, which may differ
    /// from `name` (e.g. the OSM name of a road named differently in RQRR)
    pub other_name_at_end: Option<String>,
}

/// Matching key of a street name: the normalized name of the parser (see Methodology-StreetNames.md),
/// or the plain normalized name when it cannot be parsed
pub(crate) fn street_key(name: &str, municipality_code: i32) -> String {
    parse_street(name, municipality_code)
        .map(|parsed| parsed.normalized)
        .unwrap_or_else(|_| normalize_street_name(name, false))
}

/// A distinct street name of the municipality in a source
struct SourceStreetName {
    /// `rqrr` or `osm`
    pub source: String,
    /// Without the RQRR discriminator
    pub name: String,
    /// Whether the RQRR name has a discriminator
    has_discriminator: bool,
}

/// Distinct street names of the municipality in each source: the RQRR names of the sides in the
/// municipality, except the excluded ones (unnamed, ferry links), and the OSM names
async fn street_names(municipality_code: i32) -> Result<Vec<SourceStreetName>> {
    let pool = get_shared_pool().await;
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr', {}, discriminant_odonyme_{side} IS NOT NULL FROM {} \
             WHERE municipality_code_{side} = $1 AND NOT {}",
            name_without_discriminator_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    let query = format!(
        "{} UNION {} UNION SELECT 'osm', name, false FROM {} WHERE municipality_code = $1",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table()
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(SourceStreetName {
                source: row.get(0),
                name: row.get::<Option<String>, _>(1)?,
                has_discriminator: row.get(2),
            })
        })
        .collect())
}

/// Fail when OSM streets of the municipality have no geometry, which would make them all differ from RQRR
pub(super) async fn ensure_osm_geometries(municipality_code: i32) -> Result<()> {
    let pool = get_shared_pool().await;
    let without_geometry: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM {} WHERE municipality_code = $1 AND geog IS NULL",
        get_full_streets_table()
    ))
    .bind(municipality_code)
    .fetch_one(&pool)
    .await?;
    anyhow::ensure!(
        without_geometry == 0,
        "{without_geometry} OSM streets of municipality {municipality_code} have no geometry: download them again"
    );
    Ok(())
}

/// Ends of a RQRR and OSM street of the municipality more than `ENDPOINT_GAP_TOLERANCE_METERS`
/// away from the nearest end of the same street in the other source, largest distance first.
///
/// The segments of each street are merged per source; its ends are the merged line ends that are not
/// junctions (seen only once), so a street with branches has more than two ends. The streets are
/// compared whole, not clipped at the municipal boundary, and only the streets present in both
/// sources: the names differing between the sources are reviewed separately. The streets with a
/// discriminator in RQRR are skipped: the homonymous streets of the former municipalities share the
/// same key without their discriminator, and the discriminators are validated separately. The ends
/// lying on an ignored road segment or OSM street (see `ignored_differences`) are not gaps.
/// * `street` - Key of the compared street (see `street_key`)
pub async fn get_endpoint_gaps(municipality_code: i32, street: &str) -> Result<Vec<EndpointGap>> {
    ensure_osm_geometries(municipality_code).await?;
    let pool = get_shared_pool().await;
    let keyed_names: Vec<(SourceStreetName, String)> = street_names(municipality_code)
        .await?
        .into_iter()
        .map(|name| {
            let key = street_key(&name.name, municipality_code);
            (name, key)
        })
        .collect();
    let discriminated_keys: HashSet<&String> = keyed_names
        .iter()
        .filter(|(name, _)| name.has_discriminator)
        .map(|(_, key)| key)
        .collect();
    let (mut sources, mut names, mut keys) = (Vec::new(), Vec::new(), Vec::new());
    for (name, key) in keyed_names.iter() {
        if !discriminated_keys.contains(key) && key == street {
            sources.push(name.source.clone());
            names.push(name.name.clone());
            keys.push(key.clone());
        }
    }

    let rqrr_side = |side: &str| {
        format!(
            "SELECT {} AS name, geog FROM {} WHERE municipality_code_{side} = $1 AND NOT {}",
            name_without_discriminator_sql(side),
            get_full_road_segments_table(),
            is_ended_sql("date_fin")
        )
    };
    let query = format!(
        r#"
        WITH keys AS (
            SELECT * FROM unnest($2::text[], $3::text[], $4::text[]) AS k(source, name, key)
        ), segments AS (
            SELECT 'rqrr' AS source, name, geog FROM ({gauche} UNION ALL {droite}) AS sides
            UNION ALL
            SELECT 'osm', name, geog FROM {osm} WHERE municipality_code = $1
        ), lines AS (
            SELECT k.source, k.key, MIN(k.name) AS name,
                (ST_Dump(ST_LineMerge(ST_Union(s.geog::geometry)))).geom AS line
            FROM segments s JOIN keys k USING (source, name)
            GROUP BY k.source, k.key
        ), line_ends AS (
            SELECT source, key, name, ST_StartPoint(line) AS point FROM lines
            UNION ALL
            SELECT source, key, name, ST_EndPoint(line) FROM lines
        ), street_ends AS (
            SELECT source, key, MIN(name) AS name, point FROM line_ends
            GROUP BY source, key, point
            HAVING COUNT(*) = 1
        ), gaps AS (
            SELECT e.*, nearest.point AS nearest_point, nearest.distance
            FROM street_ends e
            CROSS JOIN LATERAL (
                SELECT o.point, ST_Distance(o.point::geography, e.point::geography) AS distance
                FROM street_ends o
                WHERE o.key = e.key AND o.source <> e.source
                ORDER BY o.point::geography <-> e.point::geography
                LIMIT 1
            ) AS nearest
            WHERE nearest.distance > $5
                AND NOT EXISTS (
                    SELECT 1 FROM {table} ignored
                    WHERE ignored.id IN ({ignored_rqrr}) AND ST_DWithin(ignored.geog, e.point::geography, $5)
                    UNION ALL
                    SELECT 1 FROM {osm} ignored
                    WHERE ignored.id IN ({ignored_osm}) AND ST_DWithin(ignored.geog, e.point::geography, $5)
                )
        )
        SELECT g.source, g.name, ST_X(g.point) AS lon, ST_Y(g.point) AS lat, g.distance,
            ST_X(other.point) AS other_lon, ST_Y(other.point) AS other_lat,
            (SELECT s.name FROM segments s
             WHERE s.source <> g.source AND ST_DWithin(s.geog, g.point::geography, $5)
             ORDER BY s.geog <-> g.point::geography
             LIMIT 1) AS other_name_at_end
        FROM gaps g
        CROSS JOIN LATERAL (
            SELECT CASE WHEN g.distance <= $6 THEN g.nearest_point
                ELSE ST_ClosestPoint(ST_Collect(l.line), g.point) END AS point
            FROM lines l
            WHERE l.key = g.key AND l.source <> g.source
        ) AS other
        ORDER BY g.distance DESC
        "#,
        gauche = rqrr_side("gauche"),
        droite = rqrr_side("droite"),
        osm = get_full_streets_table(),
        table = get_full_road_segments_table(),
        ignored_rqrr = ignored_ids_sql(StreetSource::Rqrr),
        ignored_osm = ignored_ids_sql(StreetSource::Osm),
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(&sources)
        .bind(&names)
        .bind(&keys)
        .bind(ENDPOINT_GAP_TOLERANCE_METERS)
        .bind(NEAREST_END_MAX_METERS)
        .fetch_all(&pool)
        .await?;
    Ok(rows
        .iter()
        .map(|row| EndpointGap {
            source: row.get("source"),
            name: row.get("name"),
            end: [row.get("lon"), row.get("lat")],
            other_point: [row.get("other_lon"), row.get("other_lat")],
            distance_meters: row.get("distance"),
            other_name_at_end: row.get("other_name_at_end"),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_street_key_matches_the_spellings_of_both_sources() {
        for (rqrr, osm) in [
            ("Rue Sainte-Catherine Ouest", "Rue Ste-Catherine Ouest"),
            ("Avenue de l'Église", "avenue de l’Église"),
            (
                "Chemin de la Côte-Saint-Antoine",
                "CHEMIN DE LA CÔTE-SAINT-ANTOINE",
            ),
        ] {
            assert_eq!(
                street_key(rqrr, 66032),
                street_key(osm, 66032),
                "{rqrr} / {osm}"
            );
        }
    }
}
