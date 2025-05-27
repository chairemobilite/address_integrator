use anyhow::Result;
use shared::types::{
    CombinedStreetData, DbAdressesQuebecRouteRecordGeogAsText, DbDesofficializedOdonymRecord,
    DbOfficialOdonymRecord, OsmLocalizedTag, OsmStreetWithId,
};
use sqlx::FromRow;
use std::collections::HashMap;

use crate::db::{adresses_quebec, openstreetmap, quebec_odonyms};
use shared::types::{DbOpenStreetMapStreetRecord, DbOpenStreetMapStreetRecordGeogAsText};

// Local database types with FromRow derives

/// Local wrapper for OsmStreetWithId with FromRow derive for database queries
#[derive(Debug, Clone, FromRow)]
struct OsmStreetWithIdDb {
    id: i32,
    osm_id: String,
    element_type: String,
    element_id: i64,
    highway: Option<String>,
    name: Option<String>,
    name_left: Option<String>,
    name_right: Option<String>,
    int_name: Option<String>,
    loc_name: Option<String>,
    nat_name: Option<String>,
    official_name: Option<String>,
    old_name: Option<String>,
    ref_name: Option<String>,
    reg_name: Option<String>,
    short_name: Option<String>,
    sorting_name: Option<String>,
    alt_name: Option<String>,
    nickname: Option<String>,
    proposed_name: Option<String>,
    geog: Option<String>,
}

/// Local wrapper for OsmLocalizedTag with FromRow derive for database queries
#[derive(Debug, Clone, FromRow)]
struct OsmLocalizedTagDb {
    id: i32,
    street_id: i32,
    language: String,
    tag: String,
    value: String,
}

/// Local wrapper for DbOfficialOdonymRecord with FromRow derive
#[derive(Debug, Clone, FromRow)]
struct DbOfficialOdonymRecordDb {
    id: i32,
    name: Option<String>,
    mtq_number: Option<String>,
    entity_type: Option<String>,
    geographic_code: Option<i32>,
    municipality: Option<String>,
    designation: Option<String>,
    geographic_code_before_merger: Option<i32>,
    municipality_before_merger: Option<String>,
    designation_before_merger: Option<String>,
    decision_date: Option<String>,
    publication_date: Option<String>,
    linguistic_origin: Option<String>,
    specific_part: Option<String>,
    generic_part: Option<String>,
    gender: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

/// Local wrapper for DbDesofficializedOdonymRecord with FromRow derive
#[derive(Debug, Clone, FromRow)]
struct DbDesofficializedOdonymRecordDb {
    id: i32,
    original_id: Option<i32>,
    former_official_name: Option<String>,
    official_name_id: Option<i32>,
    official_name: Option<String>,
    entity_type: Option<String>,
    geographic_code: Option<i32>,
    municipality: Option<String>,
    designation: Option<String>,
    geographic_code_before_merger: Option<i32>,
    municipality_before_merger: Option<String>,
    designation_before_merger: Option<String>,
    decision_date: Option<String>,
    linguistic_origin: Option<String>,
    specific_part: Option<String>,
    generic_part: Option<String>,
    gender: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

/// Local wrapper for DbAdressesQuebecRouteRecordGeogAsText with FromRow derive
#[derive(Debug, Clone, FromRow)]
struct DbAdressesQuebecRouteRecordGeogAsTextDb {
    ogc_fid: i32,
    idrte: Option<String>,
    version: Option<String>,
    norte: Option<String>,
    clsrte: Option<String>,
    clsfnction: Option<String>,
    caractrte: Option<String>,
    gamunnom: Option<String>,
    drmunnom: Option<String>,
    gaarrnom: Option<String>,
    drarrnom: Option<String>,
    gaodogener: Option<String>,
    gaodoparti: Option<String>,
    gaodospeci: Option<String>,
    gaodoorien: Option<String>,
    gaodoreclg: Option<String>,
    gaododiscr: Option<String>,
    gaodotopos: Option<String>,
    drodogener: Option<String>,
    drodoparti: Option<String>,
    drodospeci: Option<String>,
    drodoorien: Option<String>,
    drodoreclg: Option<String>,
    drododiscr: Option<String>,
    drodotopos: Option<String>,
    gaparite: Option<String>,
    drparite: Option<String>,
    gaminadr: Option<i32>,
    gaminsuf: Option<String>,
    gamaxadr: Option<i32>,
    gamaxsuf: Option<String>,
    drminadr: Option<i32>,
    drminsuf: Option<String>,
    drmaxadr: Option<i32>,
    drmaxsuf: Option<String>,
    gestion: Option<String>,
    producteur: Option<String>,
    idproduct: Option<String>,
    qualif: Option<String>,
    geog: Option<String>,
}

// Conversion functions from database types to shared types

fn convert_osm_street_with_id(db: OsmStreetWithIdDb) -> OsmStreetWithId {
    OsmStreetWithId {
        id: db.id,
        street: DbOpenStreetMapStreetRecordGeogAsText {
            base: DbOpenStreetMapStreetRecord {
                osm_id: db.osm_id,
                element_type: db.element_type,
                element_id: db.element_id,
                highway: db.highway,
                name: db.name,
                name_left: db.name_left,
                name_right: db.name_right,
                int_name: db.int_name,
                loc_name: db.loc_name,
                nat_name: db.nat_name,
                official_name: db.official_name,
                old_name: db.old_name,
                ref_name: db.ref_name,
                reg_name: db.reg_name,
                short_name: db.short_name,
                sorting_name: db.sorting_name,
                alt_name: db.alt_name,
                nickname: db.nickname,
                proposed_name: db.proposed_name,
            },
            geog: db.geog,
        },
    }
}

fn convert_osm_localized_tag(db: OsmLocalizedTagDb) -> OsmLocalizedTag {
    OsmLocalizedTag {
        id: db.id,
        street_id: db.street_id,
        language: db.language,
        tag: db.tag,
        value: db.value,
    }
}

fn convert_official_odonym(db: DbOfficialOdonymRecordDb) -> DbOfficialOdonymRecord {
    DbOfficialOdonymRecord {
        id: db.id,
        name: db.name.unwrap_or_default(),
        mtq_number: db.mtq_number,
        entity_type: db.entity_type.unwrap_or_default(),
        geographic_code: db.geographic_code.unwrap_or_default(),
        municipality: db.municipality.unwrap_or_default(),
        designation: db.designation,
        geographic_code_before_merger: db.geographic_code_before_merger,
        municipality_before_merger: db.municipality_before_merger,
        designation_before_merger: db.designation_before_merger,
        decision_date: db.decision_date.unwrap_or_default(),
        publication_date: db.publication_date.unwrap_or_default(),
        linguistic_origin: db.linguistic_origin,
        specific_part: db.specific_part,
        generic_part: db.generic_part,
        gender: db.gender,
        created_at: db.created_at,
        updated_at: db.updated_at,
    }
}

fn convert_desofficialized_odonym(
    db: DbDesofficializedOdonymRecordDb,
) -> DbDesofficializedOdonymRecord {
    DbDesofficializedOdonymRecord {
        id: Some(db.id),
        original_id: db.original_id.unwrap_or_default(),
        former_official_name: db.former_official_name.unwrap_or_default(),
        official_name_id: db.official_name_id,
        official_name: db.official_name,
        entity_type: db.entity_type.unwrap_or_default(),
        geographic_code: db.geographic_code.unwrap_or_default(),
        municipality: db.municipality.unwrap_or_default(),
        designation: db.designation,
        geographic_code_before_merger: db.geographic_code_before_merger,
        municipality_before_merger: db.municipality_before_merger,
        designation_before_merger: db.designation_before_merger,
        decision_date: db.decision_date.unwrap_or_default(),
        linguistic_origin: db.linguistic_origin,
        specific_part: db.specific_part,
        generic_part: db.generic_part,
        gender: db.gender,
        created_at: db.created_at,
        updated_at: db.updated_at,
    }
}

fn convert_adresses_quebec_route(
    db: DbAdressesQuebecRouteRecordGeogAsTextDb,
) -> DbAdressesQuebecRouteRecordGeogAsText {
    use shared::types::DbAdressesQuebecRouteRecord;

    DbAdressesQuebecRouteRecordGeogAsText {
        base: DbAdressesQuebecRouteRecord {
            ogc_fid: db.ogc_fid,
            idrte: db.idrte.unwrap_or_default(),
            version: db.version,
            norte: db.norte.and_then(|s| s.parse().ok()),
            clsrte: db.clsrte,
            clsfnction: db.clsfnction,
            caractrte: db.caractrte,
            gamunnom: db.gamunnom,
            drmunnom: db.drmunnom,
            gaarrnom: db.gaarrnom,
            drarrnom: db.drarrnom,
            gaodogener: db.gaodogener,
            gaodoparti: db.gaodoparti,
            gaodospeci: db.gaodospeci,
            gaodoorien: db.gaodoorien,
            gaodoreclg: db.gaodoreclg,
            gaododiscr: db.gaododiscr,
            gaodotopos: db.gaodotopos,
            drodogener: db.drodogener,
            drodoparti: db.drodoparti,
            drodospeci: db.drodospeci,
            drodoorien: db.drodoorien,
            drodoreclg: db.drodoreclg,
            drododiscr: db.drododiscr,
            drodotopos: db.drodotopos,
            gaparite: db.gaparite,
            drparite: db.drparite,
            gaminadr: db.gaminadr,
            gaminsuf: db.gaminsuf,
            gamaxadr: db.gamaxadr,
            gamaxsuf: db.gamaxsuf,
            drminadr: db.drminadr,
            drminsuf: db.drminsuf,
            drmaxadr: db.drmaxadr,
            drmaxsuf: db.drmaxsuf,
            gestion: db.gestion,
            producteur: db.producteur,
            idproduct: db.idproduct,
            qualif: db.qualif,
        },
        geog: db.geog,
    }
}

/// Fetch street data from OpenStreetMap
pub async fn fetch_osm_streets(
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<OsmStreetWithId>> {
    let pool = openstreetmap::connection::get_pool().await;
    let streets_table = openstreetmap::connection::get_streets_table();

    let mut query = format!(
        r#"
        SELECT 
            id, osm_id, element_type, element_id, highway,
            name, name_left, name_right, int_name, loc_name, nat_name,
            official_name, old_name, ref_name, reg_name, short_name,
            sorting_name, alt_name, nickname, proposed_name,
            ST_AsText(geog::geometry) as geog
        FROM {}
        WHERE highway IS NOT NULL
        "#,
        streets_table
    );

    // Add municipality filter if provided
    if let Some(municipality) = municipality_name {
        query.push_str(&format!(
            " AND (name ILIKE '%{}%' OR official_name ILIKE '%{}%')",
            municipality, municipality
        ));
    }

    // Add ordering and limit
    query.push_str(" ORDER BY name");
    if let Some(limit_val) = limit {
        query.push_str(&format!(" LIMIT {}", limit_val));
    }

    let streets_db = sqlx::query_as::<_, OsmStreetWithIdDb>(&query)
        .fetch_all(pool)
        .await?;

    // Convert database types to shared types
    let streets = streets_db
        .into_iter()
        .map(convert_osm_street_with_id)
        .collect();

    Ok(streets)
}

/// Fetch localized tags for OSM streets
pub async fn fetch_osm_localized_tags(
    street_ids: &[i32],
) -> Result<HashMap<i32, Vec<OsmLocalizedTag>>> {
    if street_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let pool = openstreetmap::connection::get_pool().await;
    let localized_tags_table = openstreetmap::connection::get_localized_tags_table();

    let query = format!(
        r#"
        SELECT id, street_id, language, tag, value
        FROM {}
        WHERE street_id = ANY($1)
        ORDER BY street_id, language, tag
        "#,
        localized_tags_table
    );

    let tags_db = sqlx::query_as::<_, OsmLocalizedTagDb>(&query)
        .bind(street_ids)
        .fetch_all(pool)
        .await?;

    // Convert and group tags by street_id
    let mut grouped_tags: HashMap<i32, Vec<OsmLocalizedTag>> = HashMap::new();
    for tag_db in tags_db {
        let tag = convert_osm_localized_tag(tag_db);
        grouped_tags.entry(tag.street_id).or_default().push(tag);
    }

    Ok(grouped_tags)
}

/// Fetch official odonyms from Quebec
pub async fn fetch_quebec_official_odonyms(
    municipality_code: Option<i32>,
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbOfficialOdonymRecord>> {
    let pool = quebec_odonyms::connection::get_pool().await;
    let official_table = quebec_odonyms::connection::get_official_table();

    let mut query = format!(
        r#"
        SELECT 
            id, name, mtq_number, entity_type, geographic_code,
            municipality, designation, geographic_code_before_merger,
            municipality_before_merger, designation_before_merger,
            decision_date, publication_date, linguistic_origin,
            specific_part, generic_part, gender, created_at, updated_at
        FROM {}
        WHERE 1=1
        "#,
        official_table
    );

    let mut conditions = Vec::new();

    if let Some(code) = municipality_code {
        conditions.push(format!("geographic_code = {}", code));
    }

    if let Some(municipality) = municipality_name {
        conditions.push(format!("municipality ILIKE '%{}%'", municipality));
    }

    if !conditions.is_empty() {
        query.push_str(" AND ");
        query.push_str(&conditions.join(" AND "));
    }

    query.push_str(" ORDER BY name");
    if let Some(limit_val) = limit {
        query.push_str(&format!(" LIMIT {}", limit_val));
    }

    let odonyms_db = sqlx::query_as::<_, DbOfficialOdonymRecordDb>(&query)
        .fetch_all(pool)
        .await?;

    let odonyms = odonyms_db
        .into_iter()
        .map(convert_official_odonym)
        .collect();

    Ok(odonyms)
}

/// Fetch desofficialized odonyms from Quebec
pub async fn fetch_quebec_desofficialized_odonyms(
    municipality_code: Option<i32>,
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbDesofficializedOdonymRecord>> {
    let pool = quebec_odonyms::connection::get_pool().await;
    let desofficialized_table = quebec_odonyms::connection::get_desofficialized_table();

    let mut query = format!(
        r#"
        SELECT 
            id, original_id, former_official_name, official_name_id,
            official_name, entity_type, geographic_code, municipality,
            designation, geographic_code_before_merger, municipality_before_merger,
            designation_before_merger, decision_date, linguistic_origin,
            specific_part, generic_part, gender, created_at, updated_at
        FROM {}
        WHERE 1=1
        "#,
        desofficialized_table
    );

    let mut conditions = Vec::new();

    if let Some(code) = municipality_code {
        conditions.push(format!("geographic_code = {}", code));
    }

    if let Some(municipality) = municipality_name {
        conditions.push(format!("municipality ILIKE '%{}%'", municipality));
    }

    if !conditions.is_empty() {
        query.push_str(" AND ");
        query.push_str(&conditions.join(" AND "));
    }

    query.push_str(" ORDER BY former_official_name");
    if let Some(limit_val) = limit {
        query.push_str(&format!(" LIMIT {}", limit_val));
    }

    let odonyms_db = sqlx::query_as::<_, DbDesofficializedOdonymRecordDb>(&query)
        .fetch_all(pool)
        .await?;

    let odonyms = odonyms_db
        .into_iter()
        .map(convert_desofficialized_odonym)
        .collect();

    Ok(odonyms)
}

/// Fetch routes from Adresses Quebec
pub async fn fetch_adresses_quebec_routes(
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbAdressesQuebecRouteRecordGeogAsText>> {
    let pool = adresses_quebec::connection::get_pool().await;
    let routes_table = adresses_quebec::connection::get_routes_table();

    let mut query = format!(
        r#"
        SELECT 
            ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte,
            gamunnom, drmunnom, gaarrnom, drarrnom, gaodogener, gaodoparti,
            gaodospeci, gaodoorien, gaodoreclg, gaododiscr, gaodotopos,
            drodogener, drodoparti, drodospeci, drodoorien, drodoreclg,
            drododiscr, drodotopos, gaparite, drparite, gaminadr, gaminsuf,
            gamaxadr, gamaxsuf, drminadr, drminsuf, drmaxadr, drmaxsuf,
            gestion, producteur, idproduct, qualif,
            ST_AsText(geog::geometry) as geog
        FROM {}
        WHERE 1=1
        "#,
        routes_table
    );

    if let Some(municipality) = municipality_name {
        query.push_str(&format!(
            " AND (gamunnom ILIKE '%{}%' OR drmunnom ILIKE '%{}%')",
            municipality, municipality
        ));
    }

    query.push_str(" ORDER BY gaodogener, gaodospeci");
    if let Some(limit_val) = limit {
        query.push_str(&format!(" LIMIT {}", limit_val));
    }

    let routes_db = sqlx::query_as::<_, DbAdressesQuebecRouteRecordGeogAsTextDb>(&query)
        .fetch_all(pool)
        .await?;

    let routes = routes_db
        .into_iter()
        .map(convert_adresses_quebec_route)
        .collect();

    Ok(routes)
}

/// Fetch combined street data from all sources
pub async fn fetch_combined_street_data(
    municipality_name: Option<&str>,
    municipality_code: Option<i32>,
    limit: Option<i64>,
) -> Result<CombinedStreetData> {
    // Fetch data from all sources concurrently
    let (osm_streets, quebec_official, quebec_desofficialized, aq_routes) = tokio::try_join!(
        fetch_osm_streets(municipality_name, limit),
        fetch_quebec_official_odonyms(municipality_code, municipality_name, limit),
        fetch_quebec_desofficialized_odonyms(municipality_code, municipality_name, limit),
        fetch_adresses_quebec_routes(municipality_name, limit),
    )?;

    // Fetch localized tags for OSM streets
    let street_ids: Vec<i32> = osm_streets.iter().map(|s| s.id).collect();
    let osm_localized_tags = fetch_osm_localized_tags(&street_ids).await?;

    Ok(CombinedStreetData {
        osm_streets,
        osm_localized_tags,
        quebec_official_odonyms: quebec_official,
        quebec_desofficialized_odonyms: quebec_desofficialized,
        adresses_quebec_routes: aq_routes,
    })
}

/// Search for streets by name across all sources
pub async fn search_streets_by_name(
    street_name: &str,
    municipality_name: Option<&str>,
    municipality_code: Option<i32>,
    limit: Option<i64>,
) -> Result<CombinedStreetData> {
    let search_pattern = format!("%{}%", street_name);

    // Build more specific queries for name search
    let pool_osm = openstreetmap::connection::get_pool().await;
    let streets_table = openstreetmap::connection::get_streets_table();

    let mut osm_query = format!(
        r#"
        SELECT 
            id, osm_id, element_type, element_id, highway,
            name, name_left, name_right, int_name, loc_name, nat_name,
            official_name, old_name, ref_name, reg_name, short_name,
            sorting_name, alt_name, nickname, proposed_name,
            ST_AsText(geog::geometry) as geog
        FROM {}
        WHERE highway IS NOT NULL 
        AND (name ILIKE $1 OR official_name ILIKE $1 OR alt_name ILIKE $1)
        "#,
        streets_table
    );

    if let Some(municipality) = municipality_name {
        osm_query.push_str(&format!(
            " AND (name ILIKE '%{}%' OR official_name ILIKE '%{}%')",
            municipality, municipality
        ));
    }

    osm_query.push_str(" ORDER BY name");
    if let Some(limit_val) = limit {
        osm_query.push_str(&format!(" LIMIT {}", limit_val));
    }

    let osm_streets_db = sqlx::query_as::<_, OsmStreetWithIdDb>(&osm_query)
        .bind(&search_pattern)
        .fetch_all(pool_osm)
        .await?;

    let osm_streets: Vec<OsmStreetWithId> = osm_streets_db
        .into_iter()
        .map(convert_osm_street_with_id)
        .collect();

    // Fetch other sources with name filtering
    let (quebec_official, quebec_desofficialized, aq_routes) = tokio::try_join!(
        async {
            let pool = quebec_odonyms::connection::get_pool().await;
            let official_table = quebec_odonyms::connection::get_official_table();

            let mut query = format!(
                "SELECT id, name, mtq_number, entity_type, geographic_code, municipality, designation, geographic_code_before_merger, municipality_before_merger, designation_before_merger, decision_date, publication_date, linguistic_origin, specific_part, generic_part, gender, created_at, updated_at FROM {} WHERE name ILIKE $1",
                official_table
            );

            if let Some(code) = municipality_code {
                query.push_str(&format!(" AND geographic_code = {}", code));
            }
            if let Some(municipality) = municipality_name {
                query.push_str(&format!(" AND municipality ILIKE '%{}%'", municipality));
            }

            query.push_str(" ORDER BY name");
            if let Some(limit_val) = limit {
                query.push_str(&format!(" LIMIT {}", limit_val));
            }

            let odonyms_db = sqlx::query_as::<_, DbOfficialOdonymRecordDb>(&query)
                .bind(&search_pattern)
                .fetch_all(pool)
                .await?;

            let odonyms = odonyms_db
                .into_iter()
                .map(convert_official_odonym)
                .collect();

            Ok::<Vec<DbOfficialOdonymRecord>, anyhow::Error>(odonyms)
        },
        async {
            let pool = quebec_odonyms::connection::get_pool().await;
            let desofficialized_table = quebec_odonyms::connection::get_desofficialized_table();

            let mut query = format!(
                "SELECT id, original_id, former_official_name, official_name_id, official_name, entity_type, geographic_code, municipality, designation, geographic_code_before_merger, municipality_before_merger, designation_before_merger, decision_date, linguistic_origin, specific_part, generic_part, gender, created_at, updated_at FROM {} WHERE (former_official_name ILIKE $1 OR official_name ILIKE $1)",
                desofficialized_table
            );

            if let Some(code) = municipality_code {
                query.push_str(&format!(" AND geographic_code = {}", code));
            }
            if let Some(municipality) = municipality_name {
                query.push_str(&format!(" AND municipality ILIKE '%{}%'", municipality));
            }

            query.push_str(" ORDER BY former_official_name");
            if let Some(limit_val) = limit {
                query.push_str(&format!(" LIMIT {}", limit_val));
            }

            let odonyms_db = sqlx::query_as::<_, DbDesofficializedOdonymRecordDb>(&query)
                .bind(&search_pattern)
                .fetch_all(pool)
                .await?;

            let odonyms = odonyms_db
                .into_iter()
                .map(convert_desofficialized_odonym)
                .collect();

            Ok::<Vec<DbDesofficializedOdonymRecord>, anyhow::Error>(odonyms)
        },
        async {
            let pool = adresses_quebec::connection::get_pool().await;
            let routes_table = adresses_quebec::connection::get_routes_table();

            let mut query = format!(
                "SELECT ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte, gamunnom, drmunnom, gaarrnom, drarrnom, gaodogener, gaodoparti, gaodospeci, gaodoorien, gaodoreclg, gaododiscr, gaodotopos, drodogener, drodoparti, drodospeci, drodoorien, drodoreclg, drododiscr, drodotopos, gaparite, drparite, gaminadr, gaminsuf, gamaxadr, gamaxsuf, drminadr, drminsuf, drmaxadr, drmaxsuf, gestion, producteur, idproduct, qualif, ST_AsText(geog::geometry) as geog FROM {} WHERE (gaodogener ILIKE $1 OR gaodospeci ILIKE $1 OR drodogener ILIKE $1 OR drodospeci ILIKE $1)",
                routes_table
            );

            if let Some(municipality) = municipality_name {
                query.push_str(&format!(
                    " AND (gamunnom ILIKE '%{}%' OR drmunnom ILIKE '%{}%')",
                    municipality, municipality
                ));
            }

            query.push_str(" ORDER BY gaodogener, gaodospeci");
            if let Some(limit_val) = limit {
                query.push_str(&format!(" LIMIT {}", limit_val));
            }

            let routes_db = sqlx::query_as::<_, DbAdressesQuebecRouteRecordGeogAsTextDb>(&query)
                .bind(&search_pattern)
                .fetch_all(pool)
                .await?;

            let routes = routes_db
                .into_iter()
                .map(convert_adresses_quebec_route)
                .collect();

            Ok::<Vec<DbAdressesQuebecRouteRecordGeogAsText>, anyhow::Error>(routes)
        }
    )?;

    // Fetch localized tags for OSM streets
    let street_ids: Vec<i32> = osm_streets.iter().map(|s| s.id).collect();
    let osm_localized_tags = fetch_osm_localized_tags(&street_ids).await?;

    Ok(CombinedStreetData {
        osm_streets,
        osm_localized_tags,
        quebec_official_odonyms: quebec_official,
        quebec_desofficialized_odonyms: quebec_desofficialized,
        adresses_quebec_routes: aq_routes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_osm_streets() {
        // This test would require a test database setup
        // For now, we'll just test that the function compiles
        let result = fetch_osm_streets(Some("Montreal"), Some(10)).await;
        // In a real test environment, you would assert the result
        println!("OSM streets query test: {:?}", result.is_ok());
    }

    #[tokio::test]
    async fn test_search_streets_by_name() {
        // This test would require a test database setup
        let result = search_streets_by_name("Saint-Laurent", Some("Montreal"), None, Some(5)).await;
        println!("Street search test: {:?}", result.is_ok());
    }

    #[test]
    fn test_convert_osm_street_with_id() {
        let db_street = OsmStreetWithIdDb {
            id: 1001,
            osm_id: "way/12345".to_string(),
            element_type: "way".to_string(),
            element_id: 12345,
            highway: Some("residential".to_string()),
            name: Some("Rue Sainte-Catherine".to_string()),
            name_left: Some("Rue Sainte-Catherine Ouest".to_string()),
            name_right: Some("Rue Sainte-Catherine Est".to_string()),
            int_name: Some("Saint Catherine Street".to_string()),
            loc_name: Some("Ste-Cath".to_string()),
            nat_name: None,
            official_name: Some("Rue Sainte-Catherine".to_string()),
            old_name: Some("Rue Sainte-Catherine Ouest".to_string()),
            ref_name: None,
            reg_name: None,
            short_name: Some("Ste-Cath".to_string()),
            sorting_name: None,
            alt_name: Some("Sainte-Catherine".to_string()),
            nickname: None,
            proposed_name: None,
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
        };

        let converted = convert_osm_street_with_id(db_street);

        assert_eq!(converted.id, 1001);
        assert_eq!(converted.street.base.osm_id, "way/12345");
        assert_eq!(converted.street.base.element_type, "way");
        assert_eq!(converted.street.base.element_id, 12345);
        assert_eq!(
            converted.street.base.highway,
            Some("residential".to_string())
        );
        assert_eq!(
            converted.street.base.name,
            Some("Rue Sainte-Catherine".to_string())
        );
        assert_eq!(
            converted.street.base.name_left,
            Some("Rue Sainte-Catherine Ouest".to_string())
        );
        assert_eq!(
            converted.street.base.name_right,
            Some("Rue Sainte-Catherine Est".to_string())
        );
        assert_eq!(
            converted.street.base.int_name,
            Some("Saint Catherine Street".to_string())
        );
        assert_eq!(converted.street.base.loc_name, Some("Ste-Cath".to_string()));
        assert_eq!(converted.street.base.nat_name, None);
        assert_eq!(
            converted.street.base.official_name,
            Some("Rue Sainte-Catherine".to_string())
        );
        assert_eq!(
            converted.street.base.old_name,
            Some("Rue Sainte-Catherine Ouest".to_string())
        );
        assert_eq!(
            converted.street.base.short_name,
            Some("Ste-Cath".to_string())
        );
        assert_eq!(
            converted.street.base.alt_name,
            Some("Sainte-Catherine".to_string())
        );
        assert_eq!(
            converted.street.geog,
            Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string())
        );
    }

    #[test]
    fn test_convert_osm_street_with_id_minimal() {
        let db_street = OsmStreetWithIdDb {
            id: 1002,
            osm_id: "way/67890".to_string(),
            element_type: "way".to_string(),
            element_id: 67890,
            highway: Some("primary".to_string()),
            name: Some("Boulevard René-Lévesque".to_string()),
            name_left: None,
            name_right: None,
            int_name: None,
            loc_name: None,
            nat_name: None,
            official_name: None,
            old_name: None,
            ref_name: None,
            reg_name: None,
            short_name: None,
            sorting_name: None,
            alt_name: None,
            nickname: None,
            proposed_name: None,
            geog: None,
        };

        let converted = convert_osm_street_with_id(db_street);

        assert_eq!(converted.id, 1002);
        assert_eq!(converted.street.base.osm_id, "way/67890");
        assert_eq!(converted.street.base.element_type, "way");
        assert_eq!(converted.street.base.element_id, 67890);
        assert_eq!(converted.street.base.highway, Some("primary".to_string()));
        assert_eq!(
            converted.street.base.name,
            Some("Boulevard René-Lévesque".to_string())
        );
        assert_eq!(converted.street.base.name_left, None);
        assert_eq!(converted.street.base.official_name, None);
        assert_eq!(converted.street.geog, None);
    }

    #[test]
    fn test_convert_osm_localized_tag() {
        let db_tag = OsmLocalizedTagDb {
            id: 1,
            street_id: 1001,
            language: "fr".to_string(),
            tag: "name".to_string(),
            value: "Rue Sainte-Catherine".to_string(),
        };

        let converted = convert_osm_localized_tag(db_tag);

        assert_eq!(converted.id, 1);
        assert_eq!(converted.street_id, 1001);
        assert_eq!(converted.language, "fr");
        assert_eq!(converted.tag, "name");
        assert_eq!(converted.value, "Rue Sainte-Catherine");
    }

    #[test]
    fn test_convert_official_odonym() {
        let db_odonym = DbOfficialOdonymRecordDb {
            id: 1,
            name: Some("Rue Sainte-Catherine".to_string()),
            mtq_number: Some("MTQ-12345".to_string()),
            entity_type: Some("Voie de communication".to_string()),
            geographic_code: Some(66023),
            municipality: Some("Montréal".to_string()),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: Some("2022-01-15".to_string()),
            publication_date: Some("2022-02-01".to_string()),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Sainte-Catherine".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: None,
            created_at: None,
            updated_at: None,
        };

        let converted = convert_official_odonym(db_odonym);

        assert_eq!(converted.id, 1);
        assert_eq!(converted.name, "Rue Sainte-Catherine");
        assert_eq!(converted.mtq_number, Some("MTQ-12345".to_string()));
        assert_eq!(converted.entity_type, "Voie de communication");
        assert_eq!(converted.geographic_code, 66023);
        assert_eq!(converted.municipality, "Montréal");
        assert_eq!(converted.designation, Some("Ville".to_string()));
        assert_eq!(converted.decision_date, "2022-01-15");
        assert_eq!(converted.publication_date, "2022-02-01");
        assert_eq!(converted.linguistic_origin, Some("Français".to_string()));
        assert_eq!(
            converted.specific_part,
            Some("Sainte-Catherine".to_string())
        );
        assert_eq!(converted.generic_part, Some("Rue".to_string()));
    }

    #[test]
    fn test_convert_official_odonym_with_defaults() {
        let db_odonym = DbOfficialOdonymRecordDb {
            id: 2,
            name: None, // This should default to empty string
            mtq_number: None,
            entity_type: None,     // This should default to empty string
            geographic_code: None, // This should default to 0
            municipality: None,    // This should default to empty string
            designation: None,
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: None,    // This should default to empty string
            publication_date: None, // This should default to empty string
            linguistic_origin: None,
            specific_part: None,
            generic_part: None,
            gender: None,
            created_at: None,
            updated_at: None,
        };

        let converted = convert_official_odonym(db_odonym);

        assert_eq!(converted.id, 2);
        assert_eq!(converted.name, ""); // Default value
        assert_eq!(converted.mtq_number, None);
        assert_eq!(converted.entity_type, ""); // Default value
        assert_eq!(converted.geographic_code, 0); // Default value
        assert_eq!(converted.municipality, ""); // Default value
        assert_eq!(converted.designation, None);
        assert_eq!(converted.decision_date, ""); // Default value
        assert_eq!(converted.publication_date, ""); // Default value
    }

    #[test]
    fn test_convert_desofficialized_odonym() {
        let db_odonym = DbDesofficializedOdonymRecordDb {
            id: 1,
            original_id: Some(12346),
            former_official_name: Some("Rue Saint-Jacques".to_string()),
            official_name_id: Some(1),
            official_name: Some("Rue Saint-Jacques Ouest".to_string()),
            entity_type: Some("Voie de communication".to_string()),
            geographic_code: Some(66023),
            municipality: Some("Montréal".to_string()),
            designation: Some("Ville".to_string()),
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: Some("2020-01-15".to_string()),
            linguistic_origin: Some("Français".to_string()),
            specific_part: Some("Saint-Jacques".to_string()),
            generic_part: Some("Rue".to_string()),
            gender: None,
            created_at: None,
            updated_at: None,
        };

        let converted = convert_desofficialized_odonym(db_odonym);

        assert_eq!(converted.id, Some(1));
        assert_eq!(converted.original_id, 12346);
        assert_eq!(converted.former_official_name, "Rue Saint-Jacques");
        assert_eq!(converted.official_name_id, Some(1));
        assert_eq!(
            converted.official_name,
            Some("Rue Saint-Jacques Ouest".to_string())
        );
        assert_eq!(converted.entity_type, "Voie de communication");
        assert_eq!(converted.geographic_code, 66023);
        assert_eq!(converted.municipality, "Montréal");
        assert_eq!(converted.designation, Some("Ville".to_string()));
        assert_eq!(converted.decision_date, "2020-01-15");
        assert_eq!(converted.linguistic_origin, Some("Français".to_string()));
        assert_eq!(converted.specific_part, Some("Saint-Jacques".to_string()));
        assert_eq!(converted.generic_part, Some("Rue".to_string()));
    }

    #[test]
    fn test_convert_desofficialized_odonym_with_defaults() {
        let db_odonym = DbDesofficializedOdonymRecordDb {
            id: 2,
            original_id: None,          // Should default to 0
            former_official_name: None, // Should default to empty string
            official_name_id: None,
            official_name: None,
            entity_type: None,     // Should default to empty string
            geographic_code: None, // Should default to 0
            municipality: None,    // Should default to empty string
            designation: None,
            geographic_code_before_merger: None,
            municipality_before_merger: None,
            designation_before_merger: None,
            decision_date: None, // Should default to empty string
            linguistic_origin: None,
            specific_part: None,
            generic_part: None,
            gender: None,
            created_at: None,
            updated_at: None,
        };

        let converted = convert_desofficialized_odonym(db_odonym);

        assert_eq!(converted.id, Some(2));
        assert_eq!(converted.original_id, 0); // Default value
        assert_eq!(converted.former_official_name, ""); // Default value
        assert_eq!(converted.official_name_id, None);
        assert_eq!(converted.official_name, None);
        assert_eq!(converted.entity_type, ""); // Default value
        assert_eq!(converted.geographic_code, 0); // Default value
        assert_eq!(converted.municipality, ""); // Default value
        assert_eq!(converted.decision_date, ""); // Default value
    }

    #[test]
    fn test_convert_adresses_quebec_route() {
        let db_route = DbAdressesQuebecRouteRecordGeogAsTextDb {
            ogc_fid: 1,
            idrte: Some("RTQ2500000123".to_string()),
            version: Some("2023-01".to_string()),
            norte: Some("132".to_string()), // String that should parse to i32
            clsrte: Some("Autoroute".to_string()),
            clsfnction: Some("National".to_string()),
            caractrte: Some("Pavée".to_string()),
            gamunnom: Some("Montréal".to_string()),
            drmunnom: Some("Montréal".to_string()),
            gaarrnom: None,
            drarrnom: None,
            gaodogener: Some("Rue".to_string()),
            gaodoparti: None,
            gaodospeci: Some("Sainte-Catherine".to_string()),
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: Some("O".to_string()),
            drodogener: Some("Rue".to_string()),
            drodoparti: None,
            drodospeci: Some("Sainte-Catherine".to_string()),
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: Some("O".to_string()),
            gaparite: Some("I".to_string()),
            drparite: Some("P".to_string()),
            gaminadr: Some(101),
            gaminsuf: None,
            gamaxadr: Some(199),
            gamaxsuf: None,
            drminadr: Some(100),
            drminsuf: None,
            drmaxadr: Some(200),
            drmaxsuf: None,
            gestion: Some("Municipal".to_string()),
            producteur: Some("AQ".to_string()),
            idproduct: Some("AQ2023-01".to_string()),
            qualif: Some("1".to_string()),
            geog: Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string()),
        };

        let converted = convert_adresses_quebec_route(db_route);

        assert_eq!(converted.base.ogc_fid, 1);
        assert_eq!(converted.base.idrte, "RTQ2500000123");
        assert_eq!(converted.base.version, Some("2023-01".to_string()));
        assert_eq!(converted.base.norte, Some(132)); // Should be parsed from string
        assert_eq!(converted.base.clsrte, Some("Autoroute".to_string()));
        assert_eq!(converted.base.clsfnction, Some("National".to_string()));
        assert_eq!(converted.base.caractrte, Some("Pavée".to_string()));
        assert_eq!(converted.base.gamunnom, Some("Montréal".to_string()));
        assert_eq!(converted.base.drmunnom, Some("Montréal".to_string()));
        assert_eq!(converted.base.gaodogener, Some("Rue".to_string()));
        assert_eq!(
            converted.base.gaodospeci,
            Some("Sainte-Catherine".to_string())
        );
        assert_eq!(converted.base.gaodotopos, Some("O".to_string()));
        assert_eq!(converted.base.drodogener, Some("Rue".to_string()));
        assert_eq!(
            converted.base.drodospeci,
            Some("Sainte-Catherine".to_string())
        );
        assert_eq!(converted.base.drodotopos, Some("O".to_string()));
        assert_eq!(converted.base.gaparite, Some("I".to_string()));
        assert_eq!(converted.base.drparite, Some("P".to_string()));
        assert_eq!(converted.base.gaminadr, Some(101));
        assert_eq!(converted.base.gamaxadr, Some(199));
        assert_eq!(converted.base.drminadr, Some(100));
        assert_eq!(converted.base.drmaxadr, Some(200));
        assert_eq!(converted.base.gestion, Some("Municipal".to_string()));
        assert_eq!(converted.base.producteur, Some("AQ".to_string()));
        assert_eq!(converted.base.idproduct, Some("AQ2023-01".to_string()));
        assert_eq!(converted.base.qualif, Some("1".to_string()));
        assert_eq!(
            converted.geog,
            Some("LINESTRING(-73.5456 45.5088,-73.5432 45.5076)".to_string())
        );
    }

    #[test]
    fn test_convert_adresses_quebec_route_with_invalid_norte() {
        let db_route = DbAdressesQuebecRouteRecordGeogAsTextDb {
            ogc_fid: 2,
            idrte: Some("RTQ2500000124".to_string()),
            version: None,
            norte: Some("invalid_number".to_string()), // Invalid string that won't parse
            clsrte: None,
            clsfnction: None,
            caractrte: None,
            gamunnom: None,
            drmunnom: None,
            gaarrnom: None,
            drarrnom: None,
            gaodogener: None,
            gaodoparti: None,
            gaodospeci: None,
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: None,
            drodogener: None,
            drodoparti: None,
            drodospeci: None,
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: None,
            gaparite: None,
            drparite: None,
            gaminadr: None,
            gaminsuf: None,
            gamaxadr: None,
            gamaxsuf: None,
            drminadr: None,
            drminsuf: None,
            drmaxadr: None,
            drmaxsuf: None,
            gestion: None,
            producteur: None,
            idproduct: None,
            qualif: None,
            geog: None,
        };

        let converted = convert_adresses_quebec_route(db_route);

        assert_eq!(converted.base.ogc_fid, 2);
        assert_eq!(converted.base.idrte, "RTQ2500000124");
        assert_eq!(converted.base.version, None);
        assert_eq!(converted.base.norte, None); // Should be None because parsing failed
        assert_eq!(converted.base.clsrte, None);
        assert_eq!(converted.geog, None);
    }

    #[test]
    fn test_convert_adresses_quebec_route_with_defaults() {
        let db_route = DbAdressesQuebecRouteRecordGeogAsTextDb {
            ogc_fid: 3,
            idrte: None, // Should default to empty string
            version: None,
            norte: None,
            clsrte: None,
            clsfnction: None,
            caractrte: None,
            gamunnom: None,
            drmunnom: None,
            gaarrnom: None,
            drarrnom: None,
            gaodogener: None,
            gaodoparti: None,
            gaodospeci: None,
            gaodoorien: None,
            gaodoreclg: None,
            gaododiscr: None,
            gaodotopos: None,
            drodogener: None,
            drodoparti: None,
            drodospeci: None,
            drodoorien: None,
            drodoreclg: None,
            drododiscr: None,
            drodotopos: None,
            gaparite: None,
            drparite: None,
            gaminadr: None,
            gaminsuf: None,
            gamaxadr: None,
            gamaxsuf: None,
            drminadr: None,
            drminsuf: None,
            drmaxadr: None,
            drmaxsuf: None,
            gestion: None,
            producteur: None,
            idproduct: None,
            qualif: None,
            geog: None,
        };

        let converted = convert_adresses_quebec_route(db_route);

        assert_eq!(converted.base.ogc_fid, 3);
        assert_eq!(converted.base.idrte, ""); // Default value
        assert_eq!(converted.base.version, None);
        assert_eq!(converted.base.norte, None);
        assert_eq!(converted.geog, None);
    }
}
