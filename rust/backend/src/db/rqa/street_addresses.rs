//! RQA address points of the street of a selected RQRR road segment or OSM street, to see where the
//! street really ends.

use anyhow::Result;
use sqlx::Row;

use crate::db::combined::split_streets::{rqa_section_join_sql, rqa_section_name_sql};
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::rqa::connection::get_full_addresses_table;
use crate::db::rqa::corrected_units::{civic_with_suffix_sql, unit_sql};
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::{selected_street_names, StreetSource};

/// Whether the RQA addresses of a street name are those of the selected name, by their matching keys (see
/// `street_key`): the same name, or the selected name without discriminator, which is the name of all the
/// homonymous streets of the municipality (an OSM street without `official_name`)
fn is_selected_street(selected_key: &str, address_key: &str) -> bool {
    address_key == selected_key
        || address_key
            .split_once(" (")
            .is_some_and(|(without_discriminator, _)| without_discriminator == selected_key)
}

/// Current RQA address points (not destroyed) of the street of a RQRR road segment or an OSM street,
/// as a GeoJSON FeatureCollection with the civic number, the odonym, the unit, the postal code and the
/// address id as properties.
///
/// The addresses are those whose street name in the address validation (see `rqa_section_name_sql`) is the
/// selected one (see `is_selected_street`): a RQRR name with a discriminator only gets the addresses of that
/// discriminator, and a section those on its RQRR road segments, whatever the discriminator of their RQA name
/// when it is the wrong one of the RQRR (see `rqa_section_join_sql`); the street these road segments come from
/// does not get them.
pub async fn get_street_addresses_geojson(source: StreetSource, id: i32) -> Result<String> {
    let pool = get_shared_pool().await;
    let (mut codes, mut names) = (Vec::new(), Vec::new());
    for (name, code) in selected_street_names(source, id).await? {
        let key = street_key(&name, code);
        let rqa_names: Vec<String> = sqlx::query_scalar(&format!(
            "SELECT DISTINCT {name} FROM {} a {section} WHERE a.municipality_code = $1 AND NOT {} \
             AND a.odonyme_recompose_normal IS NOT NULL",
            get_full_addresses_table(),
            is_ended_sql("a.date_fin"),
            name = rqa_section_name_sql("a"),
            section = rqa_section_join_sql("a", "$1"),
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        for rqa_name in rqa_names {
            if is_selected_street(&key, &street_key(&rqa_name, code)) {
                codes.push(code);
                names.push(rqa_name);
            }
        }
    }
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', a.id,
            'properties', json_build_object(
                'numero', {civic},
                'odonyme', a.odonyme_recompose_normal,
                'unite', NULLIF(CONCAT_WS(' ', a.type_unite, {unit}), ''),
                'code_postal', a.code_postal,
                'identifiant_unique_adresse', a.identifiant_unique_adresse
            ),
            'geometry', ST_AsGeoJSON(a.geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM unnest($1::int[], $2::text[]) AS s(code, name)
        CROSS JOIN LATERAL (
            SELECT a.* FROM {rqa} a {section}
            WHERE a.municipality_code = s.code AND {name} = s.name AND NOT {ended} AND a.geog IS NOT NULL
        ) a
        "#,
        rqa = get_full_addresses_table(),
        ended = is_ended_sql("a.date_fin"),
        civic = civic_with_suffix_sql("a"),
        unit = unit_sql("a"),
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "s.code"),
    );
    let row = sqlx::query(&query)
        .bind(&codes)
        .bind(&names)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_selected_street() {
        // (description, selected key, address key, expected)
        let cases = [
            ("same name", "rue a", "rue a", true),
            ("same discriminator", "rue a (x)", "rue a (x)", true),
            ("selected without discriminator", "rue a", "rue a (x)", true),
            ("another discriminator", "rue a (y)", "rue a (x)", false),
            (
                "address without the selected discriminator",
                "rue a (x)",
                "rue a",
                false,
            ),
            ("another name", "rue a", "rue ab", false),
        ];
        for (description, selected_key, address_key, expected) in cases {
            assert_eq!(
                is_selected_street(selected_key, address_key),
                expected,
                "{description}"
            );
        }
    }
}
