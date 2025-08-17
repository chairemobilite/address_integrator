//! Query functions for Adresses Quebec database operations

use anyhow::Result;
use shared::types::adresses_quebec_addresses::DbAdressesQuebecAddressRecord;
use shared::types::adresses_quebec_routes::DbAdressesQuebecRouteRecordDb;
use sqlx::{Pool, Postgres, Row};

use crate::db::adresses_quebec::connection::{
    get_full_addresses_table, get_full_aq_street_names_view, get_full_routes_table, get_schema,
};
use crate::db::get_shared_pool;

/// A simplified street name record from Adresses Quebec
#[derive(Debug, Clone)]
pub struct AdressesQuebecStreet {
    pub municipality_code: i32,
    pub street_name: String,
    pub idrtes: Option<Vec<String>>,
    pub address_count: Option<i32>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

/// Fetch Adresses Quebec routes by municipality code
pub async fn fetch_aq_routes_by_municipality_code(
    municipality_code: &str,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbAdressesQuebecRouteRecordDb>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let full_routes_table = get_full_routes_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte,
           gamunnom, drmunnom, gaarrnom, drarrnom, gaodogener, gaodoparti, 
           gaodospeci, gaodoorien, gaodoreclg, gaododiscr, gaodotopos,
           drodogener, drodoparti, drodospeci, drodoorien, drodoreclg, 
           drododiscr, drodotopos, gaparite, drparite, gaminadr, gaminsuf, 
           gamaxadr, gamaxsuf, drminadr, drminsuf, drmaxadr, drmaxsuf,
           gestion, producteur, idproduct, qualif, ST_AsText(geog) as geog,
           street_name_left, street_name_right, code_int_left, code_int_right
           FROM {} 
           WHERE gamunnom ILIKE $1 OR drmunnom ILIKE $1
           ORDER BY gaodoreclg, drodoreclg
           {}"#,
        full_routes_table, limit_clause
    );

    let municipality_pattern = format!("%{}%", municipality_code);

    let rows = sqlx::query(&query)
        .bind(&municipality_pattern)
        .fetch_all(db_pool)
        .await?;

    let mut routes = Vec::new();
    for row in rows {
        routes.push(DbAdressesQuebecRouteRecordDb {
            ogc_fid: row.get("ogc_fid"),
            idrte: row.get("idrte"),
            version: row.get("version"),
            norte: row.get("norte"),
            clsrte: row.get("clsrte"),
            clsfnction: row.get("clsfnction"),
            caractrte: row.get("caractrte"),
            gamunnom: row.get("gamunnom"),
            drmunnom: row.get("drmunnom"),
            gaarrnom: row.get("gaarrnom"),
            drarrnom: row.get("drarrnom"),
            gaodogener: row.get("gaodogener"),
            gaodoparti: row.get("gaodoparti"),
            gaodospeci: row.get("gaodospeci"),
            gaodoorien: row.get("gaodoorien"),
            gaodoreclg: row.get("gaodoreclg"),
            gaododiscr: row.get("gaododiscr"),
            gaodotopos: row.get("gaodotopos"),
            drodogener: row.get("drodogener"),
            drodoparti: row.get("drodoparti"),
            drodospeci: row.get("drodospeci"),
            drodoorien: row.get("drodoorien"),
            drodoreclg: row.get("drodoreclg"),
            drododiscr: row.get("drododiscr"),
            drodotopos: row.get("drodotopos"),
            gaparite: row.get("gaparite"),
            drparite: row.get("drparite"),
            gaminadr: row.get("gaminadr"),
            gaminsuf: row.get("gaminsuf"),
            gamaxadr: row.get("gamaxadr"),
            gamaxsuf: row.get("gamaxsuf"),
            drminadr: row.get("drminadr"),
            drminsuf: row.get("drminsuf"),
            drmaxadr: row.get("drmaxadr"),
            drmaxsuf: row.get("drmaxsuf"),
            gestion: row.get("gestion"),
            producteur: row.get("producteur"),
            idproduct: row.get("idproduct"),
            qualif: row.get("qualif"),
            geog: row.get("geog"),
            street_name_left: row.get("street_name_left"),
            street_name_right: row.get("street_name_right"),
            code_int_left: row.get("code_int_left"),
            code_int_right: row.get("code_int_right"),
        });
    }

    Ok(routes)
}

/// Fetch Adresses Quebec addresses by civic number and street name
pub async fn fetch_aq_addresses_by_civic_and_street(
    civic_number: i32,
    street_name: &str,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbAdressesQuebecAddressRecord>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let full_routes_table = get_full_routes_table();
    let full_addresses_table = get_full_addresses_table();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT a.ogc_fid, a.idadr, a.version, a.statut, a.datemodif, 
           a.nocivq, a.nocivqsuf, a.seqodo, a.codemun, a.codearr, 
           a.categorie, a.nolot, a.nosqnocivq, a.caractadr, a.nbunite,
           a.idrte, a.coterte, a.qualif, a.etat, ST_AsText(a.geog) as geog
           FROM {} a
           JOIN {} r ON a.idrte = r.idrte
           WHERE a.nocivq = $1 
           AND (r.gaodoreclg ILIKE $2 OR r.drodoreclg ILIKE $2)
           ORDER BY a.nocivq, a.nocivqsuf
           {}"#,
        full_addresses_table, full_routes_table, limit_clause
    );

    let street_pattern = format!("%{}%", street_name);

    let rows = sqlx::query(&query)
        .bind(civic_number)
        .bind(&street_pattern)
        .fetch_all(db_pool)
        .await?;

    let mut addresses = Vec::new();
    for row in rows {
        // Get the WKT string and parse it to a Point
        let wkt: Option<String> = row.try_get("geog").unwrap_or(None);
        let geog = wkt
            .as_deref()
            .and_then(DbAdressesQuebecAddressRecord::parse_wkt);

        let record = DbAdressesQuebecAddressRecord {
            id: row.get("ogc_fid"),
            address_id: row.get("idadr"),
            version: row.get("version"),
            status: row.get("statut"),
            modification_date: row
                .get::<Option<chrono::NaiveDate>, _>("datemodif")
                .map(|d| d.to_string()),
            civic_number: row.get("nocivq"),
            civic_number_suffix: row.get("nocivqsuf"),
            odonym_sequence: row.get("seqodo"),
            municipality_code: row.get("codemun"),
            borough_code: row.get("codearr"),
            category: row.get("categorie"),
            lot_number: row.get("nolot"),
            civic_number_sequence: row.get("nosqnocivq"),
            address_characteristic: row.get("caractadr"),
            unit_count: row.get("nbunite"),
            route_id: row.get("idrte"),
            route_side: row.get("coterte"),
            quality: row.get("qualif"),
            state: row.get("etat"),
            geog,
        };

        addresses.push(record);
    }

    Ok(addresses)
}

/// Search for routes by street name
pub async fn search_aq_routes_by_name(
    street_name: &str,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<DbAdressesQuebecRouteRecordDb>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let schema = get_schema();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte,
           gamunnom, drmunnom, gaarrnom, drarrnom, gaodogener, gaodoparti, 
           gaodospeci, gaodoorien, gaodoreclg, gaododiscr, gaodotopos,
           drodogener, drodoparti, drodospeci, drodoorien, drodoreclg, 
           drododiscr, drodotopos, gaparite, drparite, gaminadr, gaminsuf, 
           gamaxadr, gamaxsuf, drminadr, drminsuf, drmaxadr, drmaxsuf,
           gestion, producteur, idproduct, qualif, ST_AsText(geog) as geog,
           street_name_left, street_name_right, code_int_left, code_int_right
           FROM "{}".aq_geo_aq_routes 
           WHERE gaodoreclg ILIKE $1 OR drodoreclg ILIKE $1
           ORDER BY gaodoreclg, drodoreclg
           {}"#,
        schema, limit_clause
    );

    let name_pattern = format!("%{}%", street_name);

    let rows = sqlx::query(&query)
        .bind(&name_pattern)
        .fetch_all(db_pool)
        .await?;

    let mut routes = Vec::new();
    for row in rows {
        routes.push(DbAdressesQuebecRouteRecordDb {
            ogc_fid: row.get("ogc_fid"),
            idrte: row.get("idrte"),
            version: row.get("version"),
            norte: row.get("norte"),
            clsrte: row.get("clsrte"),
            clsfnction: row.get("clsfnction"),
            caractrte: row.get("caractrte"),
            gamunnom: row.get("gamunnom"),
            drmunnom: row.get("drmunnom"),
            gaarrnom: row.get("gaarrnom"),
            drarrnom: row.get("drarrnom"),
            gaodogener: row.get("gaodogener"),
            gaodoparti: row.get("gaodoparti"),
            gaodospeci: row.get("gaodospeci"),
            gaodoorien: row.get("gaodoorien"),
            gaodoreclg: row.get("gaodoreclg"),
            gaododiscr: row.get("gaododiscr"),
            gaodotopos: row.get("gaodotopos"),
            drodogener: row.get("drodogener"),
            drodoparti: row.get("drodoparti"),
            drodospeci: row.get("drodospeci"),
            drodoorien: row.get("drodoorien"),
            drodoreclg: row.get("drodoreclg"),
            drododiscr: row.get("drododiscr"),
            drodotopos: row.get("drodotopos"),
            gaparite: row.get("gaparite"),
            drparite: row.get("drparite"),
            gaminadr: row.get("gaminadr"),
            gaminsuf: row.get("gaminsuf"),
            gamaxadr: row.get("gamaxadr"),
            gamaxsuf: row.get("gamaxsuf"),
            drminadr: row.get("drminadr"),
            drminsuf: row.get("drminsuf"),
            drmaxadr: row.get("drmaxadr"),
            drmaxsuf: row.get("drmaxsuf"),
            gestion: row.get("gestion"),
            producteur: row.get("producteur"),
            idproduct: row.get("idproduct"),
            qualif: row.get("qualif"),
            geog: row.get("geog"),
            street_name_left: row.get("street_name_left"),
            street_name_right: row.get("street_name_right"),
            code_int_left: row.get("code_int_left"),
            code_int_right: row.get("code_int_right"),
        });
    }

    Ok(routes)
}

/// Fetch street names from Adresses Quebec by municipality code with address counts
/// Uses the aq_street_names_by_municipality_code view which includes address counts
pub async fn fetch_streets_by_municipality_code(
    municipality_code: i32,
    include_idrtes: bool,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<AdressesQuebecStreet>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let aq_street_names_view = get_full_aq_street_names_view();

    let idrtes_clause = if include_idrtes { ", idrtes" } else { "" };

    // Use the view which now includes address counts
    let query = format!(
        r#"
        SELECT 
            municipality_code,
            street_name,
            address_count,
            latitude,
            longitude
            {}
        FROM {}
        WHERE municipality_code = $1
        ORDER BY street_name
        "#,
        idrtes_clause, aq_street_names_view
    );

    let rows = sqlx::query(&query)
        .bind(municipality_code)
        .fetch_all(db_pool)
        .await?;

    let street_names = rows
        .into_iter()
        .map(|row| AdressesQuebecStreet {
            municipality_code: row.get("municipality_code"),
            street_name: row.get("street_name"),
            idrtes: if include_idrtes {
                Some(row.get("idrtes"))
            } else {
                None
            },
            address_count: Some(row.get("address_count")),
            latitude: row.try_get("latitude").unwrap_or(None),
            longitude: row.try_get("longitude").unwrap_or(None),
        })
        .collect();

    Ok(street_names)
}

/// Find addresses within a given distance (meters) from a point
pub async fn find_aq_addresses_near_point(
    longitude: f64,
    latitude: f64,
    distance_meters: f64,
    limit: Option<i32>,
    pool: Option<&Pool<Postgres>>,
) -> Result<Vec<(DbAdressesQuebecAddressRecord, f64)>, sqlx::Error> {
    let db_pool = match pool {
        Some(p) => p,
        None => &get_shared_pool(None).await,
    };

    let schema = get_schema();
    let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));

    let query = format!(
        r#"SELECT a.ogc_fid, a.idadr, a.version, a.statut, a.datemodif, 
           a.nocivq, a.nocivqsuf, a.seqodo, a.codemun, a.codearr, 
           a.categorie, a.nolot, a.nosqnocivq, a.caractadr, a.nbunite,
           a.idrte, a.coterte, a.qualif, a.etat, ST_AsText(a.geog) as geog,
           ST_Distance(a.geog, ST_GeogFromText('POINT({} {})')) as distance
           FROM "{}".aq_geobati_aq_adresses a
           WHERE ST_DWithin(a.geog, ST_GeogFromText('POINT({} {})'), {})
           ORDER BY distance
           {}"#,
        longitude, latitude, schema, longitude, latitude, distance_meters, limit_clause
    );

    let rows = sqlx::query(&query).fetch_all(db_pool).await?;

    let mut results = Vec::new();
    for row in rows {
        // Get the WKT string and parse it to a Point
        let wkt: Option<String> = row.try_get("geog").unwrap_or(None);
        let geog = wkt
            .as_deref()
            .and_then(DbAdressesQuebecAddressRecord::parse_wkt);

        let record = DbAdressesQuebecAddressRecord {
            id: row.get("ogc_fid"),
            address_id: row.get("idadr"),
            version: row.get("version"),
            status: row.get("statut"),
            modification_date: row
                .get::<Option<chrono::NaiveDate>, _>("datemodif")
                .map(|d| d.to_string()),
            civic_number: row.get("nocivq"),
            civic_number_suffix: row.get("nocivqsuf"),
            odonym_sequence: row.get("seqodo"),
            municipality_code: row.get("codemun"),
            borough_code: row.get("codearr"),
            category: row.get("categorie"),
            lot_number: row.get("nolot"),
            civic_number_sequence: row.get("nosqnocivq"),
            address_characteristic: row.get("caractadr"),
            unit_count: row.get("nbunite"),
            route_id: row.get("idrte"),
            route_side: row.get("coterte"),
            quality: row.get("qualif"),
            state: row.get("etat"),
            geog,
        };

        let distance: f64 = row.get("distance");
        results.push((record, distance));
    }

    Ok(results)
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_limit_clause_construction() {
        let limit = Some(10);
        let limit_clause = limit.map_or("".to_string(), |l| format!("LIMIT {}", l));
        assert_eq!(limit_clause, "LIMIT 10");

        let no_limit: Option<i32> = None;
        let limit_clause = no_limit.map_or("".to_string(), |l| format!("LIMIT {}", l));
        assert_eq!(limit_clause, "");
    }

    // Note: Database integration tests would be located in rust/backend/tests/
    // Run with: RUN_INTEGRATION_TESTS=true cargo test --test adresses_quebec_integration_tests
}
