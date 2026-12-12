use anyhow::Result;
use shared::config::{
    RQRR_EXCLUDED_CLASSIFICATIONS, RQRR_UNNAMED_ODONYMS, RQRR_VIRTUAL_CHARACTERISTIC,
};
use sqlx::Row;
use std::collections::HashSet;

use super::connection::get_full_road_segments_table;
use super::osm_endpoint_gaps::ENDPOINT_GAP_TOLERANCE_METERS;
use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_places_table;
use crate::utils::street_names::parse_street;

/// SQL subquery of `column` of the combined street of the section of a side, when its street was split
/// with discriminators to propose to the RQRR (see `rqrr_segment_ids`), otherwise NULL. The road segments of
/// all the sections are read once for the query (a subquery without reference to the side is hashed): the
/// section is searched only for a side of one of them, few among the sides of a municipality, each search
/// reading the sections of the municipality.
/// * `side` - "gauche" or "droite"
fn section_sql(side: &str, column: &str) -> String {
    format!(
        "(CASE WHEN identifiant_unique_reseau_routier IN (SELECT unnest(c.rqrr_segment_ids) FROM {table} c \
             WHERE c.proposed_rqrr_discriminator) \
         THEN (SELECT c.{column} FROM {table} c WHERE c.proposed_rqrr_discriminator \
             AND c.municipality_code = municipality_code_{side} \
             AND identifiant_unique_reseau_routier = ANY(c.rqrr_segment_ids) LIMIT 1) END)",
        table = get_full_combined_streets_table()
    )
}

/// SQL subquery of the corrected name of the combined street with the RQRR name of a side, when it differs from
/// it only by its spelling (case, accents, `œ`), e.g. `Rue des Œillets` of Odonymie Québec for the RQRR
/// `Rue des Oeillets`, otherwise NULL
/// * `side` - "gauche" or "droite"
fn corrected_spelling_sql(side: &str) -> String {
    format!(
        "(SELECT c.corrected FROM {} c WHERE c.corrected <> c.rqrr_name AND NOT c.proposed_rqrr_discriminator \
         AND c.municipality_code = municipality_code_{side} AND c.rqrr_name = odonyme_recompose_normal_{side} \
         AND LOWER(unaccent(c.corrected)) = LOWER(unaccent(c.rqrr_name)) LIMIT 1)",
        get_full_combined_streets_table()
    )
}

/// SQL expression of the street name of a side compared with the other sources and shown on the map:
/// the name of its section (see `section_sql`), otherwise the recomposed odonym, spelled as the corrected
/// name of its combined street (see `corrected_spelling_sql`): the OSM `name` must have this spelling
/// * `side` - "gauche" or "droite"
pub(crate) fn compared_name_sql(side: &str) -> String {
    format!(
        "COALESCE({}, {}, odonyme_recompose_normal_{side})",
        section_sql(side, "corrected"),
        corrected_spelling_sql(side)
    )
}

/// SQL expression of the street name of a side compared with the OSM streets: `compared_name_sql`, with
/// the discriminator of the recomposed odonym last, as in the OSM `official_name`. The RQRR puts it before
/// the orientation, e.g. `Boulevard Dagenais (Fabreville) Ouest` for `Boulevard Dagenais Ouest (Fabreville)`.
/// * `side` - "gauche" or "droite"
pub(crate) fn osm_compared_name_sql(side: &str) -> String {
    format!(
        "COALESCE({}, {}, CASE WHEN strpos(odonyme_recompose_normal_{side}, ' (' || discriminant_odonyme_{side} || ') ') > 0 \
         THEN {} || ' (' || discriminant_odonyme_{side} || ')' ELSE odonyme_recompose_normal_{side} END)",
        section_sql(side, "corrected"),
        corrected_spelling_sql(side),
        name_without_discriminator_sql(side)
    )
}

/// SQL expression of the discriminator of a side: the one of its section (see `section_sql`), otherwise
/// the RQRR one
/// * `side` - "gauche" or "droite"
fn compared_discriminator_sql(side: &str) -> String {
    format!(
        "COALESCE({}, discriminant_odonyme_{side})",
        section_sql(side, "discriminator")
    )
}

/// SQL expression of the recomposed odonym of a side without its " (discriminator)"
/// * `side` - "gauche" or "droite"
pub(super) fn name_without_discriminator_sql(side: &str) -> String {
    format!(
        "COALESCE(REPLACE(odonyme_recompose_normal_{side}, ' (' || discriminant_odonyme_{side} || ')', ''), \
         odonyme_recompose_normal_{side})"
    )
}

/// SQL list of quoted values, e.g. `'a', 'b'`
fn sql_list(values: &[&str]) -> String {
    values
        .iter()
        .map(|value| format!("'{}'", value.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ")
}

/// SQL condition true when the segment is virtual, without a road (see `RQRR_VIRTUAL_CHARACTERISTIC`)
pub(crate) fn is_virtual_sql() -> String {
    format!("caracteristique_route IS NOT DISTINCT FROM '{RQRR_VIRTUAL_CHARACTERISTIC}'")
}

/// Whether the name of a side of a virtual segment (see `is_virtual_sql`) names a place, e.g.
/// `Île Morton` or `Lac à Jules`, instead of a street without a road, e.g. `Chemin Adam`: it has no
/// street generic
/// * `name` - Name of the side
/// * `municipality_code` - Municipality of the side, for the parser
pub(crate) fn is_place_name(name: &str, municipality_code: i32) -> bool {
    parse_street(name, municipality_code).is_ok_and(|street| street.generic.is_none())
}

/// Names of the RQRR sides of a municipality naming a place (see `is_place_name`), each with whether an
/// OSM place of this name (`name` or `official_name`) lies within `ENDPOINT_GAP_TOLERANCE_METERS` of
/// its segment
async fn get_place_side_names(municipality_code: i32) -> Result<Vec<(String, bool)>> {
    let side = |side: &str| {
        format!(
            "SELECT s.odonyme_recompose_normal_{side} AS name, EXISTS (\
                 SELECT 1 FROM {places} p \
                 WHERE s.odonyme_recompose_normal_{side} IN (p.name, p.official_name) \
                     AND ST_DWithin(p.geog, s.geog, $2)\
             ) AS in_osm \
             FROM {segments} s \
             WHERE s.municipality_code_{side} = $1 AND {} AND NOT {}",
            is_virtual_sql(),
            is_excluded_sql(side),
            places = get_full_places_table(),
            segments = get_full_road_segments_table(),
        )
    };
    let rows = sqlx::query(&format!(
        "SELECT name, bool_or(in_osm) AS in_osm FROM ({} UNION ALL {}) AS sides \
         WHERE name IS NOT NULL GROUP BY name",
        side("gauche"),
        side("droite")
    ))
    .bind(municipality_code)
    .bind(ENDPOINT_GAP_TOLERANCE_METERS)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows
        .iter()
        .map(|row| (row.get::<String, _>("name"), row.get("in_osm")))
        .filter(|(name, _)| is_place_name(name, municipality_code))
        .collect())
}

/// Normalized names of the RQRR sides of a municipality naming a place (see `is_place_name`): they need
/// no property registry name, and their OSM name is an OSM place (see `get_place_names_in_osm`)
pub async fn get_place_normalizeds(municipality_code: i32) -> Result<HashSet<String>> {
    Ok(get_place_side_names(municipality_code)
        .await?
        .iter()
        .filter_map(|(name, _)| parse_street(name, municipality_code).ok())
        .map(|street| street.normalized)
        .collect())
}

/// Names of the RQRR places of a municipality (see `is_place_name`) having an OSM place of the same name
/// at their segment: they are the OSM names of these places, an OSM place having no OSM street
pub async fn get_place_names_in_osm(municipality_code: i32) -> Result<Vec<String>> {
    Ok(get_place_side_names(municipality_code)
        .await?
        .into_iter()
        .filter_map(|(name, in_osm)| in_osm.then_some(name))
        .collect())
}

/// SQL condition true when a side is excluded from the map and the analyses: its odonym is a
/// placeholder for an unnamed road, the segment is not a street (ferry link), or the segment has ended
/// (see `is_ended_sql`)
/// * `side` - "gauche" or "droite"
pub(crate) fn is_excluded_sql(side: &str) -> String {
    format!(
        "(LOWER(odonyme_recompose_normal_{side}) IN ({}) OR classification_routiere IN ({}) OR {})",
        sql_list(&RQRR_UNNAMED_ODONYMS),
        sql_list(&RQRR_EXCLUDED_CLASSIFICATIONS),
        is_ended_sql("date_fin")
    )
}

/// Get the road segments with a side in one of the municipalities, except those excluded on both sides, as a GeoJSON FeatureCollection (WGS84,
/// not simplified) with the segment key, the odonyms (with and without discriminator, the section name for
/// a split street, see `compared_name_sql`) and the municipalities of each side, and the one-way direction
/// (`sens_circulation`) as properties
pub async fn get_road_segments_geojson(municipality_codes: &[i32]) -> Result<String> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', id,
            'properties', json_build_object(
                'identifiant_unique_reseau_routier', identifiant_unique_reseau_routier,
                'seqodo_gauche', seqodo_gauche,
                'seqodo_droite', seqodo_droite,
                'odonyme_gauche', {},
                'odonyme_droite', {},
                'discriminant_gauche', {},
                'discriminant_droite', {},
                'odonyme_sans_discriminant_gauche', {},
                'odonyme_sans_discriminant_droite', {},
                'municipality_code_gauche', municipality_code_gauche,
                'municipality_code_droite', municipality_code_droite,
                'sens_circulation', sens_circulation
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 6)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE (municipality_code_gauche = ANY($1) OR municipality_code_droite = ANY($1))
            AND NOT ({} AND {})
        "#,
        compared_name_sql("gauche"),
        compared_name_sql("droite"),
        compared_discriminator_sql("gauche"),
        compared_discriminator_sql("droite"),
        name_without_discriminator_sql("gauche"),
        name_without_discriminator_sql("droite"),
        get_full_road_segments_table(),
        is_excluded_sql("gauche"),
        is_excluded_sql("droite"),
    );
    let row = sqlx::query(&query)
        .bind(municipality_codes)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}

/// Get all the attributes of a road segment except its geometry, as a JSON array of `[column, value]`
/// pairs in the table column order, `None` when the id is unknown
pub async fn get_road_segment_attributes_json(id: i32) -> Result<Option<String>> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT (
            SELECT json_agg(json_build_array(key, value) ORDER BY position)
            FROM json_each(row_to_json(s)) WITH ORDINALITY AS attribute(key, value, position)
            WHERE key <> 'geog'
        )::text AS attributes
        FROM {} s
        WHERE id = $1
        "#,
        get_full_road_segments_table()
    );
    let row = sqlx::query(&query).bind(id).fetch_optional(&pool).await?;
    Ok(row.map(|row| row.get("attributes")))
}

/// A distinct street name of a municipality in the RQRR, with where to find it on the map
#[derive(Debug, serde::Serialize)]
pub struct StreetNameLocation {
    /// Recomposed odonym, discriminator included
    pub name: String,
    pub municipality_code: i32,
    /// Smallest id of the segments having this name on a side
    pub segment_id: i32,
    /// Extent of these segments: `[west, south, east, north]` in WGS84
    pub bounds: [f64; 4],
}

/// Query of the distinct street names of the segment sides matching `condition`, sorted by `order`
/// * `condition` - SQL condition on the side columns `name`, `name_without_discriminator`, `discriminator`
///   and `code` (municipality code)
/// * `order` - SQL ORDER BY expressions on `name` and `code`
/// * `with_sections` - Names of the sections of the split streets (see `compared_name_sql`) instead of
///   the RQRR odonyms
fn street_name_locations_query(condition: &str, order: &str, with_sections: bool) -> String {
    let side = |side: &str| {
        let (name, discriminator) = if with_sections {
            (compared_name_sql(side), compared_discriminator_sql(side))
        } else {
            (
                format!("odonyme_recompose_normal_{side}"),
                format!("discriminant_odonyme_{side}"),
            )
        };
        format!(
            "SELECT id, geog, {name} AS name, {} AS name_without_discriminator, \
             {discriminator} AS discriminator, municipality_code_{side} AS code FROM {} \
             WHERE NOT {}",
            name_without_discriminator_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    format!(
        r#"
        WITH sides AS ({gauche} UNION ALL {droite}), found AS (
            SELECT name, code, MIN(id) AS segment_id, ST_Extent(geog::geometry) AS extent
            FROM sides
            WHERE {condition}
            GROUP BY name, code
        )
        SELECT name, code, segment_id,
            ST_XMin(extent) AS west, ST_YMin(extent) AS south, ST_XMax(extent) AS east, ST_YMax(extent) AS north
        FROM found
        ORDER BY {order}
        "#,
        gauche = side("gauche"),
        droite = side("droite"),
    )
}

/// Map a row of `street_name_locations_query`
fn street_name_location(row: &sqlx::postgres::PgRow) -> StreetNameLocation {
    StreetNameLocation {
        name: row.get("name"),
        municipality_code: row.get("code"),
        segment_id: row.get("segment_id"),
        bounds: [
            row.get("west"),
            row.get("south"),
            row.get("east"),
            row.get("north"),
        ],
    }
}

/// Get the distinct street names of the municipality only differing from `name` by their discriminator
/// (another one or none), sorted by name
/// * `name` - Recomposed odonym, including `discriminator` in parentheses
pub async fn get_names_differing_by_discriminator(
    municipality_code: i32,
    name: &str,
    discriminator: Option<&str>,
) -> Result<Vec<StreetNameLocation>> {
    let pool = get_shared_pool().await;
    let query = street_name_locations_query(
        "code = $1
            AND name_without_discriminator = COALESCE(REPLACE($2, ' (' || $3 || ')', ''), $2)
            AND discriminator IS DISTINCT FROM $3",
        "name",
        false,
    );
    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .bind(name)
        .bind(discriminator)
        .fetch_all(&pool)
        .await?;
    Ok(rows.iter().map(street_name_location).collect())
}

/// Get the distinct street names of the municipality, except the excluded ones (unnamed placeholders, ferry links), sorted by name
pub async fn get_street_names(municipality_code: i32) -> Result<Vec<StreetNameLocation>> {
    let pool = get_shared_pool().await;
    let rows = sqlx::query(&street_name_locations_query("code = $1", "name", false))
        .bind(municipality_code)
        .fetch_all(&pool)
        .await?;
    Ok(rows.iter().map(street_name_location).collect())
}

/// Search the distinct street names of the municipalities containing `search_term` (case insensitive), the
/// names starting with it first, then by name. The split streets are found by the names of their sections.
pub async fn search_street_names(
    municipality_codes: &[i32],
    search_term: &str,
    limit: i64,
) -> Result<Vec<StreetNameLocation>> {
    let pool = get_shared_pool().await;
    let query = street_name_locations_query(
        "code = ANY($1) AND name ILIKE '%' || $2 || '%'",
        "name NOT ILIKE $2 || '%', name, code LIMIT $3",
        true,
    );
    let rows = sqlx::query(&query)
        .bind(municipality_codes)
        .bind(search_term)
        .bind(limit)
        .fetch_all(&pool)
        .await?;
    Ok(rows.iter().map(street_name_location).collect())
}
