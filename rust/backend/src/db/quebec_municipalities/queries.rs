use anyhow::Result;
use sqlx::Row;

use super::connection::{
    get_full_bilingual_territories_table, get_full_boroughs_table, get_full_districts_table,
    get_full_municipalities_table,
};
use crate::db::get_shared_pool;

/// A municipality record for CLI display and operations
#[derive(Debug, Clone, serde::Serialize)]
pub struct Municipality {
    pub id: i32,
    pub code_int: Option<i32>,
    pub name: String,
}

/// Search municipalities by name with fuzzy matching
/// Returns up to `limit` municipalities that match the search term
/// Requires at least 2 characters in the search term
/// Searches using case-insensitive LIKE pattern matching
pub async fn search_municipalities(search_term: &str, limit: usize) -> Result<Vec<Municipality>> {
    if search_term.len() < 2 {
        return Ok(Vec::new());
    }

    let pool = get_shared_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        r#"
        SELECT id, code_int, name 
        FROM {} 
        WHERE LOWER(name) LIKE LOWER($1) 
        ORDER BY 
            CASE 
                WHEN LOWER(name) LIKE LOWER($2) THEN 1
                WHEN LOWER(name) LIKE LOWER($3) THEN 2
                ELSE 3
            END,
            name
        LIMIT $4
        "#,
        table_name
    );

    let search_pattern = format!("%{}%", search_term);
    let starts_with_pattern = format!("{}%", search_term);
    let exact_pattern = search_term.to_string();

    let rows = sqlx::query(&query)
        .bind(&search_pattern)
        .bind(&starts_with_pattern)
        .bind(&exact_pattern)
        .bind(limit as i64)
        .fetch_all(&pool)
        .await?;

    let municipalities = rows
        .into_iter()
        .map(|row| Municipality {
            id: row.get("id"),
            code_int: row.get("code_int"),
            name: row.get("name"),
        })
        .collect();

    Ok(municipalities)
}

/// Names of the bilingual territories (article 29.1) of a municipality: the municipality itself and its
/// arrondissements. Empty when the municipality and all its arrondissements are French only.
pub async fn get_bilingual_territory_names(code_int: i32) -> Result<Vec<String>> {
    let pool = get_shared_pool().await;
    let query = format!(
        "SELECT t.name FROM {territories} t
         JOIN {municipalities} m ON m.code_int = $1
         LEFT JOIN {boroughs} a ON a.code = t.code AND a.municipality_code = m.code
         WHERE (t.territory_type = 'municipalite' AND t.code = m.code)
            OR (t.territory_type = 'arrondissement' AND a.code IS NOT NULL)
         ORDER BY t.territory_type DESC, t.name",
        territories = get_full_bilingual_territories_table(),
        municipalities = get_full_municipalities_table(),
        boroughs = get_full_boroughs_table(),
    );
    Ok(sqlx::query_scalar(&query)
        .bind(code_int)
        .fetch_all(&pool)
        .await?)
}

/// Get municipality by exact code
/// Returns the municipality with the specified code, if it exists
/// Parses the input code to integer and queries against code_int to handle zero-padded values
pub async fn get_municipality_by_code(code_int: i32) -> Result<Option<Municipality>> {
    let pool = get_shared_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        "SELECT id, code_int, name FROM {} WHERE code_int = $1",
        table_name
    );

    let row = sqlx::query(&query)
        .bind(code_int)
        .fetch_optional(&pool)
        .await?;

    Ok(row.map(|row| Municipality {
        id: row.get("id"),
        code_int: row.get("code_int"),
        name: row.get("name"),
    }))
}

/// Get the municipality boundary as a GeoJSON MultiPolygon geometry (WGS84), if it exists
pub async fn get_municipality_boundary_geojson(code_int: i32) -> Result<Option<String>> {
    let pool = get_shared_pool().await;
    let query = format!(
        "SELECT ST_AsGeoJSON(geog::geometry, 6) AS geojson FROM {} WHERE code_int = $1 AND geog IS NOT NULL",
        get_full_municipalities_table()
    );
    let row = sqlx::query(&query)
        .bind(code_int)
        .fetch_optional(&pool)
        .await?;
    Ok(row.map(|row| row.get("geojson")))
}

/// Get the municipalities whose bounding box intersects the given bounds, as a GeoJSON FeatureCollection
/// (WGS84) with the `Municipality` fields as properties. Geometries are simplified with `tolerance` degrees
/// to limit the payload size.
pub async fn get_municipalities_in_bounds_geojson(
    [west, south, east, north]: [f64; 4],
    tolerance: f64,
) -> Result<String> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'id', code_int,
            'properties', json_build_object('id', id, 'code_int', code_int, 'name', name),
            'geometry', ST_AsGeoJSON(ST_SimplifyPreserveTopology(geog::geometry, $5), 6)::json
        )), '[]'))::text AS geojson
        FROM {}
        WHERE geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography
        "#,
        get_full_municipalities_table()
    );
    let row = sqlx::query(&query)
        .bind(west)
        .bind(south)
        .bind(east)
        .bind(north)
        .bind(tolerance)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}

/// SQL query of the districts (ex: former municipalities of Laval) and arrondissements of all the municipalities,
/// to use as a subquery, with the columns `municipality_code` (`code_int` of the municipality), `kind`
/// (`arrondissement` for the arrondissements), `name` and `geog`
pub fn districts_query() -> String {
    format!(
        r#"
        SELECT municipality_code, kind, name, geog FROM {districts}
        UNION ALL
        SELECT m.code_int, 'arrondissement', a.name, a.geog
        FROM {boroughs} a JOIN {municipalities} m ON m.code = a.municipality_code
        WHERE a.geog IS NOT NULL
        "#,
        districts = get_full_districts_table(),
        boroughs = get_full_boroughs_table(),
        municipalities = get_full_municipalities_table(),
    )
}

/// Get the districts and arrondissements of the municipalities (see `districts_query`) as a GeoJSON
/// FeatureCollection (WGS84), with their `kind` and `name` as properties
pub async fn get_districts_geojson(municipality_codes: &[i32]) -> Result<String> {
    let pool = get_shared_pool().await;
    let query = format!(
        r#"
        SELECT json_build_object('type', 'FeatureCollection', 'features', COALESCE(json_agg(json_build_object(
            'type', 'Feature',
            'properties', json_build_object('kind', kind, 'name', name),
            'geometry', ST_AsGeoJSON(geog::geometry, 6)::json
        )), '[]'))::text AS geojson
        FROM ({}) AS districts
        WHERE municipality_code IN (SELECT unnest($1::int[]))
        "#,
        districts_query()
    );
    let row = sqlx::query(&query)
        .bind(municipality_codes)
        .fetch_one(&pool)
        .await?;
    Ok(row.get("geojson"))
}

/// Name of the former municipality (district of the kind `former_municipality`, see `districts_query`) of each
/// point, none outside the former municipalities or without any in the municipality. A point on a limit is in the
/// first one in alphabetical order.
///
/// * `code` - Municipality code (`code_int`)
/// * `points` - (longitude, latitude) points
pub async fn former_municipality_names(
    code: i32,
    points: &[(f64, f64)],
) -> Result<Vec<Option<String>>> {
    let areas = format!(
        "SELECT name, geog FROM {} WHERE municipality_code = $1 AND kind = 'former_municipality'",
        get_full_districts_table()
    );
    area_names(&areas, code, points).await
}

/// Name in OSM (see `osm_borough_name`) of the borough (arrondissement) of each point, none outside the boroughs or
/// without any in the municipality. A point on a limit is in the first one in alphabetical order.
///
/// * `code` - Municipality code (`code_int`)
/// * `points` - (longitude, latitude) points
pub async fn borough_names(code: i32, points: &[(f64, f64)]) -> Result<Vec<Option<String>>> {
    let areas = format!(
        "SELECT name, geog FROM {} WHERE municipality_code::int = $1",
        get_full_boroughs_table()
    );
    let names = area_names(&areas, code, points).await?;
    Ok(names
        .into_iter()
        .map(|name| name.map(|name| osm_borough_name(&name)))
        .collect())
}

/// Boroughs whose name in OSM is not the one of the arrondissements table with en dashes, and their name in OSM (see
/// `osm_borough_name`)
const OTHER_OSM_BOROUGH_NAMES: [(&str, &str); 2] = [
    ("Pierrefonds - Roxboro", "Pierrefonds-Roxboro"),
    ("des Nations", "Les Nations"),
];

/// Name of a borough as the OSM boundaries have it (`boundary=administrative`, read on 2026-12-25): an en dash
/// between its parts, which the arrondissements table separates by a spaced or a double hyphen
/// (`Rosemont–La Petite-Patrie`), and the apostrophe missing in the table (`L'Île-Bizard`)
///
/// * `name` - Name of the arrondissements table
fn osm_borough_name(name: &str) -> String {
    OTHER_OSM_BOROUGH_NAMES
        .iter()
        .find(|(in_table, _)| *in_table == name)
        .map_or_else(
            || {
                name.replace(" - ", "–")
                    .replace("--", "–")
                    .replace("LÎle", "L'Île")
            },
            |(_, in_osm)| in_osm.to_string(),
        )
}

/// Name of the area of each point, none outside the areas. A point on a limit is in the first one in alphabetical
/// order.
///
/// * `areas` - SQL of the `name` and `geog` of the areas of the municipality, whose code is `$1`
/// * `code` - Municipality code (`code_int`)
/// * `points` - (longitude, latitude) points
async fn area_names(areas: &str, code: i32, points: &[(f64, f64)]) -> Result<Vec<Option<String>>> {
    let (lons, lats): (Vec<f64>, Vec<f64>) = points.iter().copied().unzip();
    // As geometries: ST_Covers is about 30 times slower on geographies
    let names = sqlx::query_scalar(&format!(
        "WITH areas AS MATERIALIZED (SELECT name, geog::geometry AS geom FROM ({areas}) AS a) \
         SELECT (SELECT a.name FROM areas a WHERE ST_Covers(a.geom, ST_Point(p.lon, p.lat, 4326)) \
         ORDER BY a.name LIMIT 1) \
         FROM unnest($2::float8[], $3::float8[]) WITH ORDINALITY AS p(lon, lat, index) \
         ORDER BY p.index"
    ))
    .bind(code)
    .bind(&lons)
    .bind(&lats)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(names)
}

/// Get municipality by ID
/// Returns the municipality with the specified ID, if it exists
pub async fn get_municipality_by_id(id: i32) -> Result<Option<Municipality>> {
    let pool = get_shared_pool().await;
    let table_name = get_full_municipalities_table();

    let query = format!(
        "SELECT id, code_int, name FROM {} WHERE id = $1",
        table_name
    );

    let row = sqlx::query(&query).bind(id).fetch_optional(&pool).await?;

    Ok(row.map(|row| Municipality {
        id: row.get("id"),
        code_int: row.get("code_int"),
        name: row.get("name"),
    }))
}

/// Get all municipalities
/// Returns all municipalities from the database
pub async fn get_all_municipalities(pool: &sqlx::PgPool) -> Result<Vec<Municipality>> {
    let table_name = get_full_municipalities_table();

    let query = format!(
        "SELECT id, code_int, name FROM {} ORDER BY name",
        table_name
    );

    let rows = sqlx::query(&query).fetch_all(pool).await?;

    let municipalities = rows
        .into_iter()
        .map(|row| Municipality {
            id: row.get("id"),
            code_int: row.get("code_int"),
            name: row.get("name"),
        })
        .collect();

    Ok(municipalities)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_osm_borough_name() {
        // (name of the arrondissements table, expected name)
        let cases = [
            ("Ville-Marie", "Ville-Marie"),
            ("Rosemont - La Petite-Patrie", "Rosemont–La Petite-Patrie"),
            (
                "Brompton--Rock Forest--Saint-Élie--Deauville",
                "Brompton–Rock Forest–Saint-Élie–Deauville",
            ),
            (
                "LÎle-Bizard - Sainte-Geneviève",
                "L'Île-Bizard–Sainte-Geneviève",
            ),
            ("Pierrefonds - Roxboro", "Pierrefonds-Roxboro"),
            ("des Nations", "Les Nations"),
        ];
        for (name, expected) in cases {
            assert_eq!(osm_borough_name(name), expected);
        }
    }

    #[tokio::test]
    async fn test_search_municipalities_empty_term() {
        let result = search_municipalities("", 10).await.unwrap();
        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn test_search_municipalities_short_term() {
        let result = search_municipalities("a", 10).await.unwrap();
        assert!(result.is_empty());
    }
}
