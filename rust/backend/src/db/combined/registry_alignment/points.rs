//! Points of the property registry units and of the RQA addresses placed on their doors, saved together

use std::collections::HashSet;

use anyhow::{ensure, Result};
use serde::Deserialize;
use sqlx::PgConnection;

use super::tile::RqaLink;
use crate::db::combined::address_decisions::ensure_point;
use crate::db::combined::connection::get_full_combined_separated_units_table;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_property_registry_table;
use crate::db::property_registry::nearby_streets::forget_nearby_streets;
use crate::db::rqa::connection::{
    get_full_addresses_table as get_full_rqa_table, get_full_moved_points_table,
};

/// Units moved to the same point
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitsPoint {
    /// `id_provinc` of the units
    pub ids: Vec<String>,
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    /// `geog_changed_entrance_aligned` of the units: true for a point placed on its door, its former value for an
    /// undone move
    pub aligned: Option<bool>,
    /// Whether they are separated by hand from their OSM door
    pub separated: bool,
    /// Whether the point is only approximate (`geog_approximate`), e.g. without visible door
    pub approximate: bool,
    /// Largest distance between an approximate point and the right one, in meters, None when unknown
    /// (`geog_approximate_max_error_distance_m`)
    pub max_error_m: Option<i32>,
}

/// RQA addresses moved together
#[derive(Debug, Deserialize)]
pub struct RqaPointMove {
    /// `identifiant_unique_adresse` of the addresses
    pub ids: Vec<String>,
    /// None to put them back at their point in the RQA
    pub moved: Option<MovedRqaPoint>,
}

/// New point of RQA addresses
#[derive(Debug, Deserialize)]
pub struct MovedRqaPoint {
    /// WGS84 degrees
    pub lon: f64,
    pub lat: f64,
    pub link: RqaLink,
}

/// Refuse to save anything of the alignment with a copy of the property registry
pub(super) fn ensure_reference(reference: bool) -> Result<()> {
    ensure!(
        reference,
        "The property registry is a copy: nothing is saved (DB_PROPERTY_REGISTRY_IS_REFERENCE is not true)"
    );
    Ok(())
}

/// Save the points of units in the property registry and the ones of RQA addresses in the moved points of the RQA: all
/// of them, or none when it fails
///
/// * `reference` - Whether the property registry read is the reference one (see
///   `property_registry::connection::is_reference`)
///
/// # Errors
///
/// When the property registry is a copy, where nothing is written, when a unit or a RQA address is unknown or on two
/// points, when a point is not in WGS84 degrees, or when the largest error of a point is not positive, or is the one
/// of a point which is not approximate
pub async fn save_points(
    points: &[UnitsPoint],
    rqa_points: &[RqaPointMove],
    reference: bool,
) -> Result<()> {
    ensure_reference(reference)?;
    let mut ids: HashSet<&str> = HashSet::new();
    for point in points {
        ensure_point((point.lon, point.lat))?;
        ensure!(!point.ids.is_empty(), "Point without unit");
        ensure!(
            (point.max_error_m).is_none_or(|distance| point.approximate && distance > 0),
            "Invalid largest error of a point"
        );
        for id in &point.ids {
            ensure!(ids.insert(id), "Property registry unit moved twice");
        }
    }
    let mut rqa_ids: HashSet<&str> = HashSet::new();
    for point in rqa_points {
        if let Some(moved) = &point.moved {
            ensure_point((moved.lon, moved.lat))?;
        }
        ensure!(!point.ids.is_empty(), "Point without RQA address");
        for id in &point.ids {
            ensure!(rqa_ids.insert(id), "RQA address moved twice");
        }
    }
    let mut transaction = get_shared_pool().await.begin().await?;
    for point in points {
        save_units_point(&mut transaction, point).await?;
    }
    for point in rqa_points {
        save_rqa_point(&mut transaction, point).await?;
    }
    transaction.commit().await?;
    // The points of the units changed: the streets near them are to search again
    forget_nearby_streets();
    Ok(())
}

/// Save the point of units. One query by point: joined to a list of points, the remote property registry (postgres_fdw)
/// would be read and locked whole.
async fn save_units_point(connection: &mut PgConnection, point: &UnitsPoint) -> Result<()> {
    let table = get_full_property_registry_table();
    let saved = sqlx::query(&format!(
        "UPDATE {table} SET geog = ST_Point($2, $3, 4326)::geography, geog_changed_entrance_aligned = true, \
         geog_approximate = $4, geog_approximate_max_error_distance_m = $5 \
         WHERE id_provinc = ANY($1::text[])"
    ))
    .bind(&point.ids)
    .bind(point.lon)
    .bind(point.lat)
    .bind(point.approximate)
    .bind(point.max_error_m)
    .execute(&mut *connection)
    .await?;
    ensure!(
        saved.rows_affected() == point.ids.len() as u64,
        "Property registry unit not found"
    );
    if point.aligned != Some(true) {
        // Apart: a trigger flags as aligned the units whose point changes
        sqlx::query(&format!(
            "UPDATE {table} SET geog_changed_entrance_aligned = $2 WHERE id_provinc = ANY($1::text[])"
        ))
        .bind(&point.ids)
        .bind(point.aligned)
        .execute(&mut *connection)
        .await?;
    }
    let separated_units = get_full_combined_separated_units_table();
    let query = if point.separated {
        format!(
            "INSERT INTO {separated_units} (id_provinc) SELECT unnest($1::text[]) ON CONFLICT DO NOTHING"
        )
    } else {
        format!("DELETE FROM {separated_units} WHERE id_provinc IN (SELECT unnest($1::text[]))")
    };
    sqlx::query(&query)
        .bind(&point.ids)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

/// Save the new point of RQA addresses, or forget it when they are back at their point in the RQA
async fn save_rqa_point(connection: &mut PgConnection, point: &RqaPointMove) -> Result<()> {
    let moved_points = get_full_moved_points_table();
    let Some(moved) = &point.moved else {
        sqlx::query(&format!(
            "DELETE FROM {moved_points} WHERE identifiant_unique_adresse IN (SELECT unnest($1::text[]))"
        ))
        .bind(&point.ids)
        .execute(connection)
        .await?;
        return Ok(());
    };
    let saved = sqlx::query(&format!(
        "INSERT INTO {moved_points} (identifiant_unique_adresse, geog, id_provinc, no_lot, osm_node_id) \
         SELECT identifiant_unique_adresse, ST_Point($2, $3, 4326)::geography, $4, $5, $6 \
         FROM {} WHERE identifiant_unique_adresse IN (SELECT unnest($1::text[])) \
         ON CONFLICT (identifiant_unique_adresse) DO UPDATE SET geog = EXCLUDED.geog, \
             id_provinc = EXCLUDED.id_provinc, no_lot = EXCLUDED.no_lot, osm_node_id = EXCLUDED.osm_node_id",
        get_full_rqa_table()
    ))
    .bind(&point.ids)
    .bind(moved.lon)
    .bind(moved.lat)
    .bind(&moved.link.unit_id)
    .bind(&moved.link.lot)
    .bind(moved.link.osm_node_id)
    .execute(connection)
    .await?;
    ensure!(
        saved.rows_affected() == point.ids.len() as u64,
        "RQA address not found"
    );
    Ok(())
}
