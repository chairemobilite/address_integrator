//! Street names of a municipality whose part in parentheses is known as a discriminator. The other names with
//! parentheses are invalid: the parentheses only separate the discriminator from the name of a street (see
//! Methodology-StreetNames.md).

use anyhow::Result;

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table as get_full_osm_streets_table;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_addresses_table;
use crate::db::rqrr::connection::get_full_road_segments_table;

/// Street names of the municipality with a known discriminator: the RQRR and RQA odonyms with their
/// discriminator (`discriminant_odonyme`) in parentheses, the OSM official names, of a street or of one of its
/// sides, and the sections of the streets split by hand
pub async fn get_discriminated_names(municipality_code: i32) -> Result<Vec<String>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT odonyme_recompose_normal_{side} FROM {} WHERE municipality_code_{side} = $1 AND NOT {} \
             AND strpos(odonyme_recompose_normal_{side}, ' (' || discriminant_odonyme_{side} || ')') > 0",
            get_full_road_segments_table(),
            is_ended_sql("date_fin")
        )
    };
    let osm_name = |column: &str| {
        format!(
            "SELECT {column} FROM {} WHERE municipality_code = $1 AND {column} <> ''",
            get_full_osm_streets_table()
        )
    };
    let query = format!(
        "{} UNION {} \
         UNION SELECT odonyme_recompose_normal FROM {} WHERE municipality_code = $1 \
             AND strpos(odonyme_recompose_normal, ' (' || discriminant_odonyme || ')') > 0 \
         UNION {} UNION {} UNION {} \
         UNION SELECT corrected FROM {} WHERE municipality_code = $1 AND proposed_rqrr_discriminator \
             AND corrected IS NOT NULL",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_rqa_addresses_table(),
        osm_name("official_name"),
        osm_name("official_name_left"),
        osm_name("official_name_right"),
        get_full_combined_streets_table()
    );
    Ok(sqlx::query_scalar(&query)
        .bind(municipality_code)
        .fetch_all(&get_shared_pool().await)
        .await?)
}
