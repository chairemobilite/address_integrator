//! Query functions for Property Registry database operations

use crate::db::property_registry::connection::{
    get_full_addresses_table, get_full_property_registry_table, get_pool, get_schema,
};
use anyhow::Result;
use geo::point;
use shared::types::property_registry::DbPropertyRegistryRecord;
use sqlx::{Pool, Postgres, Row};
use std::collections::HashSet;

/// Street name record from property registry view
#[derive(Debug, Clone)]
pub struct PropertyRegistryStreetName {
    pub municipality_code: i32,
    pub street_name: String,
    pub id_provincs: Vec<String>,
}

/// Property Registry Address record from database
#[derive(Debug, Clone)]
pub struct DbPropertyRegistryAddressRecord {
    pub id: i32,
    pub id_provinc: String,
    pub code_mun: Option<String>,
    pub code_int: Option<i32>,
    pub postal_code: Option<String>,
    pub address_civic_number_start: Option<i32>,
    pub address_civic_letter_start: Option<String>,
    pub address_civic_number_end: Option<i32>,
    pub address_civic_letter_end: Option<String>,
    pub code_generique_adresse: Option<i16>,
    pub code_lien_adresse: Option<i16>,
    pub address_street_name: Option<String>,
    pub code_orientation_adresse: Option<i16>,
    pub address_app_number: Option<String>,
    pub address_complement: Option<String>,
    pub value_changed: Option<bool>,
}

/// Fetch Property Registry records by municipality code
pub async fn fetch_pr_records_by_municipality_code(
    municipality_code: i32,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbPropertyRegistryRecord>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let table_name = get_full_property_registry_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT id_provinc, is_new, date_entree, anrole, code_utilisation, code_mun, code_int,
           land_width_m, land_area_sq_m, building_levels, building_start_date,
           building_start_date_is_estimated, building_levels_area_sq_m, code_lien_physique,
           building_flats, building_rental_rooms, building_non_flats_spaces,
           value_land, value_building, value_total, geog_changed_entrance_aligned,
           geog_changed_entrance_aligned_distance_m, value_changed, postal_code,
           non_contiguous_addresses, addresses, addresses_text, code_utilisation_description,
           count_addresses, mat18_building_id, mat18_local_id, count_locals_in_building,
           count_flats_in_building, geog_approximate, geog_approximate_max_error_distance_m,
           geog_approximate_note, addresses_count, is_in_od_montreal, is_ignored,
           ST_AsGeoJSON(geog) as geog_json
           FROM {}
           WHERE code_int = $1
           ORDER BY id_provinc
           {}"#,
        table_name, limit_clause
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(db_pool)
        .await?;

    let mut records = Vec::new();
    for row in rows {
        let geog_json: Option<String> = row.get("geog_json");
        let geog = geog_json.and_then(|json| {
            // Parse GeoJSON to Point
            if let Ok(geojson) = serde_json::from_str::<serde_json::Value>(&json) {
                if let Some(coords) = geojson.get("coordinates").and_then(|c| c.as_array()) {
                    if coords.len() >= 2 {
                        if let (Some(x), Some(y)) = (coords[0].as_f64(), coords[1].as_f64()) {
                            return Some(point!(x: x, y: y));
                        }
                    }
                }
            }
            None
        });

        let record = DbPropertyRegistryRecord {
            id_provinc: row.get("id_provinc"),
            is_new: row.get("is_new"),
            date_entree: row.get("date_entree"),
            anrole: row.get("anrole"),
            code_utilisation: row.get("code_utilisation"),
            code_mun: row.get("code_mun"),
            code_int: row.get("code_int"),
            land_width_m: row.get("land_width_m"),
            land_area_sq_m: row.get("land_area_sq_m"),
            building_levels: row.get("building_levels"),
            building_start_date: row.get("building_start_date"),
            building_start_date_is_estimated: row.get("building_start_date_is_estimated"),
            building_levels_area_sq_m: row.get("building_levels_area_sq_m"),
            code_lien_physique: row.get("code_lien_physique"),
            building_flats: row.get("building_flats"),
            building_rental_rooms: row.get("building_rental_rooms"),
            building_non_flats_spaces: row.get("building_non_flats_spaces"),
            value_land: row.get("value_land"),
            value_building: row.get("value_building"),
            value_total: row.get("value_total"),
            geog_changed_entrance_aligned: row.get("geog_changed_entrance_aligned"),
            geog_changed_entrance_aligned_distance_m: row
                .get("geog_changed_entrance_aligned_distance_m"),
            value_changed: row.get("value_changed"),
            postal_code: row.get("postal_code"),
            non_contiguous_addresses: row.get("non_contiguous_addresses"),
            addresses: row.get("addresses"),
            addresses_text: row.get("addresses_text"),
            code_utilisation_description: row.get("code_utilisation_description"),
            count_addresses: row.get("count_addresses"),
            mat18_building_id: row.get("mat18_building_id"),
            mat18_local_id: row.get("mat18_local_id"),
            count_locals_in_building: row.get("count_locals_in_building"),
            count_flats_in_building: row.get("count_flats_in_building"),
            geog_approximate: row.get("geog_approximate"),
            geog_approximate_max_error_distance_m: row.get("geog_approximate_max_error_distance_m"),
            geog_approximate_note: row.get("geog_approximate_note"),
            addresses_count: row.get("addresses_count"),
            is_in_od_montreal: row.get("is_in_od_montreal"),
            is_ignored: row.get("is_ignored"),
            geog,
        };

        records.push(record);
    }

    Ok(records)
}

/// Fetch street names from property registry view by municipality code
pub async fn fetch_street_names_by_municipality_code(
    municipality_code: i32,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<PropertyRegistryStreetName>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let schema = get_schema();

    let query = format!(
        r#"
        SELECT
            municipality_code,
            street_name,
            id_provincs
        FROM {}.property_registry_street_names_by_municipality_code
        WHERE municipality_code = $1
        ORDER BY street_name
    "#,
        schema
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(db_pool)
        .await?;

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = PropertyRegistryStreetName {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            id_provincs: row.get("id_provincs"),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Search street names from property registry view by name pattern and municipality code
pub async fn search_street_names_by_pattern(
    name_pattern: &str,
    municipality_code: Option<i32>,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<PropertyRegistryStreetName>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let (where_clause, bind_count) = if municipality_code.is_some() {
        (
            "WHERE LOWER(street_name) LIKE LOWER($1) AND code_int = $2",
            2,
        )
    } else {
        ("WHERE LOWER(street_name) LIKE LOWER($1)", 1)
    };

    let query = format!(
        r#"
        SELECT code_int, street_name
        FROM property_registry_street_names_by_municipality_code
        {}
        ORDER BY street_name
        {}
        "#,
        where_clause, limit_clause
    );

    let search_pattern = format!("%{}%", name_pattern);

    let rows = if bind_count == 2 {
        sqlx::query(&query)
            .bind(&search_pattern)
            .bind(municipality_code.unwrap_or(0))
            .fetch_all(db_pool)
            .await?
    } else {
        sqlx::query(&query)
            .bind(&search_pattern)
            .fetch_all(db_pool)
            .await?
    };

    let mut street_names = Vec::new();
    for row in rows {
        let street_name = PropertyRegistryStreetName {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            id_provincs: row.get("id_provincs"),
        };
        street_names.push(street_name);
    }

    Ok(street_names)
}

/// Search Property Registry records by address street name pattern
pub async fn search_pr_records_by_address_street(
    street_pattern: &str,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbPropertyRegistryRecord>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let table_name = get_full_property_registry_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT id_provinc, is_new, date_entree, anrole, code_utilisation, code_mun, code_int,
           land_width_m, land_area_sq_m, building_levels, building_start_date,
           building_start_date_is_estimated, building_levels_area_sq_m, code_lien_physique,
           building_flats, building_rental_rooms, building_non_flats_spaces,
           value_land, value_building, value_total, geog_changed_entrance_aligned,
           geog_changed_entrance_aligned_distance_m, value_changed, postal_code,
           non_contiguous_addresses, addresses, addresses_text, code_utilisation_description,
           count_addresses, mat18_building_id, mat18_local_id, count_locals_in_building,
           count_flats_in_building, geog_approximate, geog_approximate_max_error_distance_m,
           geog_approximate_note, addresses_count, is_in_od_montreal, is_ignored,
           ST_AsGeoJSON(geog) as geog_json
           FROM {}
           WHERE addresses_text ILIKE $1
           ORDER BY addresses_text, id_provinc
           {}"#,
        table_name, limit_clause
    );

    let pattern = format!("%{}%", street_pattern);

    let rows = sqlx::query(&query)
        .bind(&pattern)
        .fetch_all(db_pool)
        .await?;

    let mut records = Vec::new();
    for row in rows {
        let geog_json: Option<String> = row.get("geog_json");
        let geog = geog_json.and_then(|json| {
            // Parse GeoJSON to Point
            if let Ok(geojson) = serde_json::from_str::<serde_json::Value>(&json) {
                if let Some(coords) = geojson.get("coordinates").and_then(|c| c.as_array()) {
                    if coords.len() >= 2 {
                        if let (Some(x), Some(y)) = (coords[0].as_f64(), coords[1].as_f64()) {
                            return Some(point!(x: x, y: y));
                        }
                    }
                }
            }
            None
        });

        let record = DbPropertyRegistryRecord {
            id_provinc: row.get("id_provinc"),
            is_new: row.get("is_new"),
            date_entree: row.get("date_entree"),
            anrole: row.get("anrole"),
            code_utilisation: row.get("code_utilisation"),
            code_mun: row.get("code_mun"),
            code_int: row.get("code_int"),
            land_width_m: row.get("land_width_m"),
            land_area_sq_m: row.get("land_area_sq_m"),
            building_levels: row.get("building_levels"),
            building_start_date: row.get("building_start_date"),
            building_start_date_is_estimated: row.get("building_start_date_is_estimated"),
            building_levels_area_sq_m: row.get("building_levels_area_sq_m"),
            code_lien_physique: row.get("code_lien_physique"),
            building_flats: row.get("building_flats"),
            building_rental_rooms: row.get("building_rental_rooms"),
            building_non_flats_spaces: row.get("building_non_flats_spaces"),
            value_land: row.get("value_land"),
            value_building: row.get("value_building"),
            value_total: row.get("value_total"),
            geog_changed_entrance_aligned: row.get("geog_changed_entrance_aligned"),
            geog_changed_entrance_aligned_distance_m: row
                .get("geog_changed_entrance_aligned_distance_m"),
            value_changed: row.get("value_changed"),
            postal_code: row.get("postal_code"),
            non_contiguous_addresses: row.get("non_contiguous_addresses"),
            addresses: row.get("addresses"),
            addresses_text: row.get("addresses_text"),
            code_utilisation_description: row.get("code_utilisation_description"),
            count_addresses: row.get("count_addresses"),
            mat18_building_id: row.get("mat18_building_id"),
            mat18_local_id: row.get("mat18_local_id"),
            count_locals_in_building: row.get("count_locals_in_building"),
            count_flats_in_building: row.get("count_flats_in_building"),
            geog_approximate: row.get("geog_approximate"),
            geog_approximate_max_error_distance_m: row.get("geog_approximate_max_error_distance_m"),
            geog_approximate_note: row.get("geog_approximate_note"),
            addresses_count: row.get("addresses_count"),
            is_in_od_montreal: row.get("is_in_od_montreal"),
            is_ignored: row.get("is_ignored"),
            geog,
        };

        records.push(record);
    }

    Ok(records)
}

/// Find Property Registry records near a point within a distance
pub async fn find_pr_records_near_point(
    longitude: f64,
    latitude: f64,
    distance_meters: f64,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbPropertyRegistryRecord>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let table_name = get_full_property_registry_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT id_provinc, is_new, date_entree, anrole, code_utilisation, code_mun, code_int,
           land_width_m, land_area_sq_m, building_levels, building_start_date,
           building_start_date_is_estimated, building_levels_area_sq_m, code_lien_physique,
           building_flats, building_rental_rooms, building_non_flats_spaces,
           value_land, value_building, value_total, geog_changed_entrance_aligned,
           geog_changed_entrance_aligned_distance_m, value_changed, postal_code,
           non_contiguous_addresses, addresses, addresses_text, code_utilisation_description,
           count_addresses, mat18_building_id, mat18_local_id, count_locals_in_building,
           count_flats_in_building, geog_approximate, geog_approximate_max_error_distance_m,
           geog_approximate_note, addresses_count, is_in_od_montreal, is_ignored,
           ST_Distance(geog, ST_GeogFromText($1)) as distance,
           ST_X(geog::geometry) as longitude, ST_Y(geog::geometry) as latitude,
           ST_AsGeoJSON(geog) as geog_json
           FROM {}
           WHERE ST_DWithin(geog, ST_GeogFromText($1), $2)
           ORDER BY distance
           {}"#,
        table_name, limit_clause
    );

    let point_wkt = format!("POINT({} {})", longitude, latitude);

    let rows = sqlx::query(&query)
        .bind(&point_wkt)
        .bind(distance_meters)
        .fetch_all(db_pool)
        .await?;

    let mut records = Vec::new();
    for row in rows {
        let geog_json: Option<String> = row.get("geog_json");
        let geog = geog_json.and_then(|json| {
            // Parse GeoJSON to Point
            if let Ok(geojson) = serde_json::from_str::<serde_json::Value>(&json) {
                if let Some(coords) = geojson.get("coordinates").and_then(|c| c.as_array()) {
                    if coords.len() >= 2 {
                        if let (Some(x), Some(y)) = (coords[0].as_f64(), coords[1].as_f64()) {
                            return Some(point!(x: x, y: y));
                        }
                    }
                }
            }
            None
        });

        let base = DbPropertyRegistryRecord {
            id_provinc: row.get("id_provinc"),
            is_new: row.get("is_new"),
            date_entree: row.get("date_entree"),
            anrole: row.get("anrole"),
            code_utilisation: row.get("code_utilisation"),
            code_mun: row.get("code_mun"),
            code_int: row.get("code_int"),
            land_width_m: row.get("land_width_m"),
            land_area_sq_m: row.get("land_area_sq_m"),
            building_levels: row.get("building_levels"),
            building_start_date: row.get("building_start_date"),
            building_start_date_is_estimated: row.get("building_start_date_is_estimated"),
            building_levels_area_sq_m: row.get("building_levels_area_sq_m"),
            code_lien_physique: row.get("code_lien_physique"),
            building_flats: row.get("building_flats"),
            building_rental_rooms: row.get("building_rental_rooms"),
            building_non_flats_spaces: row.get("building_non_flats_spaces"),
            value_land: row.get("value_land"),
            value_building: row.get("value_building"),
            value_total: row.get("value_total"),
            geog_changed_entrance_aligned: row.get("geog_changed_entrance_aligned"),
            geog_changed_entrance_aligned_distance_m: row
                .get("geog_changed_entrance_aligned_distance_m"),
            value_changed: row.get("value_changed"),
            postal_code: row.get("postal_code"),
            non_contiguous_addresses: row.get("non_contiguous_addresses"),
            addresses: row.get("addresses"),
            addresses_text: row.get("addresses_text"),
            code_utilisation_description: row.get("code_utilisation_description"),
            count_addresses: row.get("count_addresses"),
            mat18_building_id: row.get("mat18_building_id"),
            mat18_local_id: row.get("mat18_local_id"),
            count_locals_in_building: row.get("count_locals_in_building"),
            count_flats_in_building: row.get("count_flats_in_building"),
            geog_approximate: row.get("geog_approximate"),
            geog_approximate_max_error_distance_m: row.get("geog_approximate_max_error_distance_m"),
            geog_approximate_note: row.get("geog_approximate_note"),
            addresses_count: row.get("addresses_count"),
            is_in_od_montreal: row.get("is_in_od_montreal"),
            is_ignored: row.get("is_ignored"),
            geog,
        };

        records.push(base);
    }

    Ok(records)
}

/// Fetch Property Registry addresses by property ID
pub async fn fetch_pr_addresses_by_property_id(
    id_provinc: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbPropertyRegistryAddressRecord>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let table_name = get_full_addresses_table();

    let query = format!(
        r#"SELECT id, id_provinc, code_mun, code_int, postal_code, address_civic_number_start,
           address_civic_letter_start, address_civic_number_end, address_civic_letter_end,
           code_generique_adresse, code_lien_adresse, address_street_name,
           code_orientation_adresse, address_app_number, address_complement, value_changed
           FROM {}
           WHERE id_provinc = $1
           ORDER BY id"#,
        table_name
    );

    let rows = sqlx::query(&query)
        .bind(id_provinc)
        .fetch_all(db_pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        let address = DbPropertyRegistryAddressRecord {
            id: row.get("id"),
            id_provinc: row.get("id_provinc"),
            code_mun: row.get("code_mun"),
            code_int: row.get("code_int"),
            postal_code: row.get("postal_code"),
            address_civic_number_start: row.get("address_civic_number_start"),
            address_civic_letter_start: row.get("address_civic_letter_start"),
            address_civic_number_end: row.get("address_civic_number_end"),
            address_civic_letter_end: row.get("address_civic_letter_end"),
            code_generique_adresse: row.get("code_generique_adresse"),
            code_lien_adresse: row.get("code_lien_adresse"),
            address_street_name: row.get("address_street_name"),
            code_orientation_adresse: row.get("code_orientation_adresse"),
            address_app_number: row.get("address_app_number"),
            address_complement: row.get("address_complement"),
            value_changed: row.get("value_changed"),
        };

        addresses.push(address);
    }

    Ok(addresses)
}

fn get_lookup_table_full_name(base_name: &str) -> String {
    let prefix = std::env::var("DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX")
        .unwrap_or_else(|_| "prop_reg_lookup".to_string());
    let schema = get_schema();
    if prefix.is_empty() {
        format!("{}.{}", schema, base_name)
    } else {
        format!("{}.{}_{}", schema, prefix, base_name)
    }
}

/// Fetch all 'descriptio' from a given lookup table and return them as a lowercase HashSet
pub async fn fetch_lookup_descriptio_as_hashset(
    table_base_name: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<HashSet<String>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => get_pool().await,
    };

    let full_table_name = get_lookup_table_full_name(table_base_name);

    let query = format!("SELECT descriptio FROM {}", full_table_name);
    let rows = sqlx::query(&query).fetch_all(db_pool).await?;

    let descriptions = rows
        .iter()
        .filter_map(|row| {
            row.try_get::<Option<String>, _>("descriptio")
                .ok()
                .flatten()
        })
        .map(|s| s.trim().to_lowercase())
        .collect();

    Ok(descriptions)
}
