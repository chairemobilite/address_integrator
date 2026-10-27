//! Property registry units of the street of a selected RQRR road segment or OSM street, to compare
//! where the street has addresses in each source.

use anyhow::Result;
use sqlx::Row;

use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table, get_full_pr_street_names_view, get_full_property_registry_table,
};
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::{selected_street_names, StreetSource};

/// Points of the property registry units having an address on the street of a RQRR road segment or an
/// OSM street, as a GeoJSON FeatureCollection with the street name as property. The units without civic
/// number (e.g. vacant lots) are not returned.
///
/// The property registry names have no discriminator: they are matched by their key (see `street_key`)
/// with the selected name, with and without its discriminator. For a selected name with a discriminator,
/// the units linked to another section of the street (see `source_links`) are not returned.
pub async fn get_street_addresses_geojson(source: StreetSource, id: i32) -> Result<String> {
    let pool = get_shared_pool(None).await;
    let (mut codes, mut names, mut selected) = (Vec::new(), Vec::new(), Vec::new());
    for (name, code) in selected_street_names(source, id).await? {
        let without_discriminator = name.split(" (").next().unwrap_or(&name);
        let keys = [
            street_key(&name, code),
            street_key(without_discriminator, code),
        ];
        let pr_names = sqlx::query(&format!(
            "SELECT street_name FROM {} WHERE municipality_code = $1",
            get_full_pr_street_names_view()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        for row in pr_names {
            let pr_name: String = row.get(0);
            if keys.contains(&street_key(&pr_name, code)) {
                codes.push(code);
                names.push(pr_name);
                selected.push(name.clone());
            }
        }
    }
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object('odonyme', s.name),
            'geometry', ST_AsGeoJSON(p.geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM unnest($1::int[], $2::text[], $3::text[]) AS s(code, name, selected)
        JOIN {view} v ON v.municipality_code = s.code AND v.street_name = s.name
        JOIN {units} p ON p.id_provinc = ANY(v.id_provincs)
        WHERE p.geog IS NOT NULL AND EXISTS (
            SELECT 1 FROM {addresses} a
            WHERE a.id_provinc = p.id_provinc AND a.address_civic_number_start > 0
        ) AND (s.selected NOT LIKE '% (%' OR NOT EXISTS (
            SELECT 1 FROM {links} l JOIN {combined} c ON c.id = l.combined_street_id
            WHERE l.source = 'pr' AND l.source_id = p.id_provinc AND l.source_street_name = v.street_name
                AND COALESCE(c.corrected, c.rqrr_name) <> s.selected
        ))
        "#,
        view = get_full_pr_street_names_view(),
        units = get_full_property_registry_table(),
        addresses = get_full_addresses_table(),
        links = get_full_combined_street_source_links_table(),
        combined = get_full_combined_streets_table()
    );
    let row = sqlx::query(&query)
        .bind(&codes)
        .bind(&names)
        .bind(&selected)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}
