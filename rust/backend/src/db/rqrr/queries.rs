use anyhow::Result;
use sqlx::Row;

use super::connection::get_full_table_name;
use crate::db::get_shared_pool;

/// Get the road segments with a side in one of the municipalities, as a GeoJSON FeatureCollection (WGS84,
/// not simplified) with the segment key, the odonyms and the municipalities of each side as properties
pub async fn get_road_segments_geojson(municipality_codes: &[i32]) -> Result<String> {
    let pool = get_shared_pool(None).await;
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', id,
            'properties', json_build_object(
                'identifiant_unique_reseau_routier', identifiant_unique_reseau_routier,
                'seqodo_gauche', seqodo_gauche,
                'seqodo_droite', seqodo_droite,
                'odonyme_gauche', odonyme_recompose_normal_gauche,
                'odonyme_droite', odonyme_recompose_normal_droite,
                'discriminant_gauche', discriminant_odonyme_gauche,
                'discriminant_droite', discriminant_odonyme_droite,
                'municipality_code_gauche', municipality_code_gauche,
                'municipality_code_droite', municipality_code_droite
            ),
            'geometry', ST_AsGeoJSON(geog::geometry, 6)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE municipality_code_gauche = ANY($1) OR municipality_code_droite = ANY($1)
        "#,
        get_full_table_name()
    );
    let row = sqlx::query(&query)
        .bind(municipality_codes)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}
