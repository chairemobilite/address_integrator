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
use crate::db::property_registry::matched_names::get_pr_names_by_key;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::{selected_street_names, StreetSource};

/// Points of the property registry units having an address on the street of a RQRR road segment or an
/// OSM street, as a GeoJSON FeatureCollection with the street name, the unit id, its addresses and the
/// section it is linked to (see `source_links`) as properties. The units without civic
/// number (e.g. vacant lots) are not returned.
///
/// The property registry names have no discriminator: they are matched by their key (see
/// `get_pr_names_by_key`) with the selected name, with and without its discriminator. For a selected name with a discriminator,
/// only the units linked to this section of the street (see `source_links`) are returned: the doubtful
/// units, not linked, are shown on no section.
pub async fn get_street_addresses_geojson(source: StreetSource, id: i32) -> Result<String> {
    let (mut codes, mut names, mut selected) = (Vec::new(), Vec::new(), Vec::new());
    for (name, code) in selected_street_names(source, id).await? {
        let without_discriminator = name.split(" (").next().unwrap_or(&name);
        let mut keys = vec![
            street_key(&name, code),
            street_key(without_discriminator, code),
        ];
        keys.dedup();
        let pr_names_by_key = get_pr_names_by_key(code).await?;
        for pr_name in keys
            .iter()
            .filter_map(|key| pr_names_by_key.get(key))
            .flatten()
        {
            if !names.contains(pr_name) {
                codes.push(code);
                names.push(pr_name.clone());
                selected.push(name.clone());
            }
        }
    }
    units_geojson(&codes, &names, &selected, true).await
}

/// Points of the property registry units of the street with the key (see `get_pr_names_by_key`), e.g. a
/// street of the property registry only. The
/// units without civic number are returned too: such a street often has only vacant lots or islands.
pub async fn get_named_street_addresses_geojson(
    municipality_code: i32,
    key: &str,
) -> Result<String> {
    let names = get_pr_names_by_key(municipality_code)
        .await?
        .remove(key)
        .unwrap_or_default();
    units_geojson(&vec![municipality_code; names.len()], &names, &names, false).await
}

/// GeoJSON of the units of the property registry street names (`codes` and `names`), only those with a
/// civic number when `civic_only`; for a `selected` name with a discriminator of a street in sections, only
/// the units linked to it
async fn units_geojson(
    codes: &[i32],
    names: &[String],
    selected: &[String],
    civic_only: bool,
) -> Result<String> {
    // The units are joined on the unnested ids of the street names: with the property registry of another server
    // (postgres_fdw), an equality is sent to the remote server, while `= ANY(id_provincs)` reads all its units
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object(
                'odonyme', s.name,
                'id_provinc', p.id_provinc,
                'adresses', p.addresses_text,
                'section', link.section,
                'distance_m', round(link.distance_m),
                'liaison', link.method
            ),
            'geometry', ST_AsGeoJSON(p.geog::geometry, 7)::json
        )), '[]'))::text AS geojson
        FROM unnest($1::int[], $2::text[], $3::text[]) AS s(code, name, selected)
        JOIN {view} v ON v.municipality_code = s.code AND v.street_name = s.name
        CROSS JOIN LATERAL unnest(v.id_provincs) AS u(id_provinc)
        JOIN {units} p ON p.id_provinc = u.id_provinc
        LEFT JOIN LATERAL (
            SELECT COALESCE(c.corrected, c.rqrr_name) AS section, l.distance_m, l.method::text AS method
            FROM {links} l JOIN {combined} c ON c.id = l.combined_street_id
            WHERE l.source = 'pr' AND l.source_id = p.id_provinc AND l.source_street_name = v.street_name
        ) link ON true
        WHERE p.geog IS NOT NULL AND (NOT $4 OR EXISTS (
            SELECT 1 FROM {addresses} a
            WHERE a.id_provinc = p.id_provinc AND a.address_civic_number_start > 0
        )) AND (s.selected NOT LIKE '% (%' OR link.section = s.selected OR NOT EXISTS (
            SELECT 1 FROM {links} l JOIN {combined} c ON c.id = l.combined_street_id
            WHERE l.source = 'pr' AND l.source_street_name = v.street_name AND c.municipality_code = s.code
        ))
        "#,
        view = get_full_pr_street_names_view(),
        units = get_full_property_registry_table(),
        addresses = get_full_addresses_table(),
        links = get_full_combined_street_source_links_table(),
        combined = get_full_combined_streets_table()
    );
    let row = sqlx::query(&query)
        .bind(codes)
        .bind(names)
        .bind(selected)
        .bind(civic_only)
        .fetch_one(&get_shared_pool(None).await)
        .await?;
    Ok(row.get("geojson"))
}
