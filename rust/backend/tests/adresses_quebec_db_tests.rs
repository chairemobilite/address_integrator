mod common;

// NOTE: These integration tests can run in parallel!
// Each test uses unique, non-overlapping ID ranges to ensure complete test isolation:
// - test_adresses_quebec_routes_basic_operations: 1000000-1000999
// - test_adresses_quebec_addresses_basic_operations: 1001000-1001999
// - test_adresses_quebec_units_basic_operations: 1002000-1002999
// - test_adresses_quebec_postal_code_points_basic_operations: 1003000-1003999
// - test_adresses_quebec_join_tables_operations: 1004000-1004999
// - test_adresses_quebec_geography_operations: 1005000-1005999
// - test_adresses_quebec_query_functions: 1006000-1006999
// - test_adresses_quebec_spatial_queries: 1007000-1007999
// - test_adresses_quebec_trigger_functions: 1008000-1008999
//
// Note: Municipality code integer columns (code_int_left, code_int_right) and
// street name columns (street_name_left, street_name_right) are populated
// manually during AQ data import via the setup documentation (setupAdressesQuebec.md)
//
// Run with: RUN_INTEGRATION_TESTS=true cargo test --test adresses_quebec_integration_tests
// Or all tests: RUN_INTEGRATION_TESTS=true cargo test

use backend::db::adresses_quebec::connection::get_schema;
use backend::db::adresses_quebec::queries::{
    fetch_aq_addresses_by_civic_and_street, fetch_aq_routes_by_municipality_code,
    find_aq_addresses_near_point, search_aq_routes_by_name,
};
use chrono::NaiveDate;
use sqlx::{Pool, Postgres, Row};

/// Insert test route data for Adresses Quebec
async fn insert_test_route(pool: &Pool<Postgres>, route_id: i32) -> Result<String, sqlx::Error> {
    let schema = get_schema();
    let route_id_str = format!("RTQ{:010}", route_id);

    sqlx::query(&format!(
        r#"INSERT INTO "{}".aq_geo_aq_routes 
           (ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte, 
            gamunnom, drmunnom, gaodogener, gaodospeci, gaodoreclg, 
            drodogener, drodospeci, drodoreclg, gaminadr, gamaxadr, 
            drminadr, drmaxadr, gestion, producteur, qualif, geog,
            street_name_left, street_name_right, code_int_left, code_int_right)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, 
           ST_GeogFromText('LINESTRING(-73.5456 45.5088, -73.5466 45.5098)'), $23, $24, $25, $26)"#,
        schema
    ))
    .bind(route_id)
    .bind(&route_id_str)
    .bind("2024.1")
    .bind(2500)
    .bind("VOIE URBAINE")
    .bind("COLLECTOR")
    .bind("BIDIRECTIONNEL")
    .bind("Montreal")
    .bind("Montreal")
    .bind("RUE")
    .bind("TEST")
    .bind("Rue Test")
    .bind("RUE")
    .bind("TEST")
    .bind("Rue Test")
    .bind(1)
    .bind(999)
    .bind(2)
    .bind(998)
    .bind("MTQ")
    .bind("AQ")
    .bind("1")
    .bind("Rue Test Gauche")    // $23 - street_name_left  
    .bind("Rue Test Droite")    // $24 - street_name_right
    .bind(66023)                // $25 - code_int_left
    .bind(66023)                // $26 - code_int_right
    .execute(pool)
    .await?;

    Ok(route_id_str)
}

/// Insert test address data for Adresses Quebec
async fn insert_test_address(
    pool: &Pool<Postgres>,
    address_id: i32,
    route_id: &str,
) -> Result<String, sqlx::Error> {
    let schema = get_schema();
    let address_id_str = format!("AQ{:010}", address_id);

    sqlx::query(&format!(
        r#"INSERT INTO "{}".aq_geobati_aq_adresses 
           (ogc_fid, idadr, version, statut, datemodif, nocivq, nocivqsuf, 
            seqodo, codemun, codearr, categorie, nolot, nosqnocivq, 
            caractadr, nbunite, idrte, coterte, qualif, etat, geog)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, 
           ST_GeogFromText('POINT(-73.5461 45.5093)'))"#,
        schema
    ))
    .bind(address_id)
    .bind(&address_id_str)
    .bind("2024.1")
    .bind("ACT")
    .bind(NaiveDate::from_ymd_opt(2024, 1, 15).unwrap())
    .bind(123)
    .bind("A")
    .bind(1)
    .bind("66023")
    .bind("66023")
    .bind("RES")
    .bind("1234567")
    .bind(1)
    .bind("PRINCIPAL")
    .bind(1)
    .bind(route_id)
    .bind("G")
    .bind("1")
    .bind("ACTIF")
    .execute(pool)
    .await?;

    Ok(address_id_str)
}

/// Insert test unit data for Adresses Quebec
async fn insert_test_unit(
    pool: &Pool<Postgres>,
    unit_id: i32,
    address_id: &str,
) -> Result<String, sqlx::Error> {
    let schema = get_schema();
    let unit_id_str = format!("UN{:010}", unit_id);

    sqlx::query(&format!(
        r#"INSERT INTO "{}".aq_geobati_aq_unites 
           (ogc_fid, idunite, version, statut, datemodif, numunite, 
            suffunite, idadr, typeunite, geog)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 
           ST_GeogFromText('POINT(-73.5461 45.5093)'))"#,
        schema
    ))
    .bind(unit_id)
    .bind(&unit_id_str)
    .bind("2024.1")
    .bind("ACT")
    .bind(NaiveDate::from_ymd_opt(2024, 1, 15).unwrap())
    .bind("101")
    .bind("A")
    .bind(address_id)
    .bind("LOGEMENT")
    .execute(pool)
    .await?;

    Ok(unit_id_str)
}

/// Insert test postal code point data
async fn insert_test_postal_code_point(
    pool: &Pool<Postgres>,
    point_id: i32,
) -> Result<String, sqlx::Error> {
    let schema = get_schema();
    let point_id_str = format!("CP{:010}", point_id);
    let postal_code = format!("H{:02X}", point_id % 256);

    sqlx::query(&format!(
        r#"INSERT INTO "{}".aq_geo_aq_codes_postaux 
           (ogc_fid, idcodpos, version, codpos, nbadr, geog)
           VALUES ($1, $2, $3, $4, $5, 
           ST_GeogFromText('POINT(-73.5456 45.5088)'))"#,
        schema
    ))
    .bind(point_id)
    .bind(&point_id_str)
    .bind("2024.1")
    .bind(&postal_code)
    .bind(1)
    .execute(pool)
    .await?;

    Ok(postal_code)
}

/// Clean up all test data ranges used by Adresses Quebec integration tests
async fn cleanup_all_test_data(pool: &Pool<Postgres>) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    println!("🔄 Starting cleanup operation...");

    // Use a transaction with timeout
    let mut tx = match tokio::time::timeout(std::time::Duration::from_secs(10), pool.begin()).await
    {
        Ok(result) => result?,
        Err(_) => {
            println!("⚠️ Transaction start timed out");
            return Err(sqlx::Error::PoolTimedOut);
        }
    };

    println!("🗑️ Deleting test data...");

    // Define all delete operations
    let delete_operations = vec![
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_cp_adresses WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_nolot_adresses WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_unites WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_adresses WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geo_aq_routes WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geo_aq_codes_postaux WHERE ogc_fid BETWEEN 1000000 AND 1999999"#,
            schema
        ),
    ];

    // Execute each delete operation with error handling
    for (i, query) in delete_operations.iter().enumerate() {
        match sqlx::query(query).execute(&mut *tx).await {
            Ok(_) => println!("✅ Delete operation {} completed", i + 1),
            Err(e) => println!("⚠️ Error in delete operation {}: {}", i + 1, e),
        }
    }

    // Commit the transaction
    println!("✅ Committing transaction...");
    match tx.commit().await {
        Ok(_) => println!("✅ Cleanup completed successfully"),
        Err(e) => println!("⚠️ Error committing transaction: {}", e),
    }

    Ok(())
}

/// Integration tests for Adresses Quebec cleanup functions
/// This test should run first to ensure a clean state
#[tokio::test]
async fn aaa_test_adresses_quebec_cleanup_all_data() {
    skip_if_no_integration_tests!();

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;

    println!("🧪 Testing cleanup of all test data ranges");

    // Run the cleanup function
    match cleanup_all_test_data(&pool).await {
        Ok(_) => println!("✅ Cleanup successful"),
        Err(e) => println!("⚠️ Cleanup error: {}", e),
    }

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool");
    pool.close().await;
}

/// Cleanup test data for a specific ID range
async fn cleanup_test_data_range(
    pool: &Pool<Postgres>,
    start_id: i32,
    end_id: i32,
) -> Result<(), sqlx::Error> {
    let schema = get_schema();
    println!("🧹 Cleaning up test data range {}-{}", start_id, end_id);

    // Clean up in dependency order: join tables -> units -> addresses -> routes -> postal code points
    // Use a more robust approach with error handling for each step

    // Use a transaction to ensure atomicity
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(e) => {
            println!("⚠️ Failed to start transaction: {}", e);
            return Err(e);
        }
    };

    // 1. Clean up join tables first
    let join_tables = [
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_cp_adresses WHERE ogc_fid BETWEEN $1 AND $2"#,
            schema
        ),
        format!(
            r#"DELETE FROM "{}".aq_geobati_aq_nolot_adresses WHERE ogc_fid BETWEEN $1 AND $2"#,
            schema
        ),
    ];

    for (i, query) in join_tables.iter().enumerate() {
        match sqlx::query(query)
            .bind(start_id)
            .bind(end_id)
            .execute(&mut *tx)
            .await
        {
            Ok(_) => println!("✅ Join table {} cleanup completed", i + 1),
            Err(e) => println!("⚠️ Error in join table {} cleanup: {}", i + 1, e),
        }
    }

    // 2. Clean up units
    match sqlx::query(&format!(
        r#"DELETE FROM "{}".aq_geobati_aq_unites WHERE ogc_fid BETWEEN $1 AND $2"#,
        schema
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(&mut *tx)
    .await
    {
        Ok(_) => println!("✅ Units cleanup completed"),
        Err(e) => println!("⚠️ Error in units cleanup: {}", e),
    }

    // 3. Clean up addresses
    match sqlx::query(&format!(
        r#"DELETE FROM "{}".aq_geobati_aq_adresses WHERE ogc_fid BETWEEN $1 AND $2"#,
        schema
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(&mut *tx)
    .await
    {
        Ok(_) => println!("✅ Addresses cleanup completed"),
        Err(e) => println!("⚠️ Error in addresses cleanup: {}", e),
    }

    // 4. Clean up routes
    match sqlx::query(&format!(
        r#"DELETE FROM "{}".aq_geo_aq_routes WHERE ogc_fid BETWEEN $1 AND $2"#,
        schema
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(&mut *tx)
    .await
    {
        Ok(_) => println!("✅ Routes cleanup completed"),
        Err(e) => println!("⚠️ Error in routes cleanup: {}", e),
    }

    // 5. Clean up postal code points
    match sqlx::query(&format!(
        r#"DELETE FROM "{}".aq_geo_aq_codes_postaux WHERE ogc_fid BETWEEN $1 AND $2"#,
        schema
    ))
    .bind(start_id)
    .bind(end_id)
    .execute(&mut *tx)
    .await
    {
        Ok(_) => println!("✅ Postal code points cleanup completed"),
        Err(e) => println!("⚠️ Error in postal code points cleanup: {}", e),
    }

    // Commit the transaction
    match tx.commit().await {
        Ok(_) => println!("✅ Cleanup transaction committed"),
        Err(e) => {
            println!("⚠️ Failed to commit cleanup transaction: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

/// Integration tests for Adresses Quebec routes table
/// These tests require a real database connection and can run in parallel.
/// Each test uses unique ID ranges to ensure complete isolation.
#[tokio::test]
async fn test_adresses_quebec_routes_basic_operations() {
    skip_if_no_integration_tests!();

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting routes basic operations test");

    // Use unique ID range: 1000000-1000999
    let base_id = 1000001;

    // Test route insertion
    let route_id = insert_test_route(&pool, base_id)
        .await
        .expect("Failed to insert test route");

    // Test route query
    let query_result = sqlx::query(&format!(
        r#"SELECT ogc_fid, idrte, version, norte, clsrte, gaodoreclg, drodoreclg, 
           ST_AsText(geog) as geog_text FROM "{}".aq_geo_aq_routes 
           WHERE ogc_fid = $1"#,
        schema
    ))
    .bind(base_id)
    .fetch_one(&pool)
    .await;

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999)
        .await
        .expect("Failed to cleanup test data");

    // Assertions
    assert!(query_result.is_ok(), "Route query should succeed");
    let row = query_result.unwrap();
    assert_eq!(row.get::<i32, _>("ogc_fid"), base_id);
    assert_eq!(row.get::<Option<String>, _>("idrte"), Some(route_id));
    assert_eq!(
        row.get::<Option<String>, _>("version"),
        Some("2024.1".to_string())
    );
    assert_eq!(row.get::<Option<i32>, _>("norte"), Some(2500));
    assert_eq!(
        row.get::<Option<String>, _>("clsrte"),
        Some("VOIE URBAINE".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("gaodoreclg"),
        Some("Rue Test".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("drodoreclg"),
        Some("Rue Test".to_string())
    );

    let geog_text = row.get::<Option<String>, _>("geog_text");
    assert!(geog_text.is_some());
    assert!(geog_text.unwrap().starts_with("LINESTRING"));

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for routes test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec addresses table
#[tokio::test]
async fn test_adresses_quebec_addresses_basic_operations() {
    skip_if_no_integration_tests!();

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting addresses basic operations test");

    // Use unique ID range: 1001000-1001999
    let base_id = 1001001;
    let route_base_id = 1001001;

    // First insert a route (required for foreign key)
    let route_id = insert_test_route(&pool, route_base_id)
        .await
        .expect("Failed to insert test route");

    // Test address insertion
    let address_id = insert_test_address(&pool, base_id, &route_id)
        .await
        .expect("Failed to insert test address");

    // Test address query
    let query_result = sqlx::query(&format!(
        r#"SELECT ogc_fid, idadr, version, statut, nocivq, nocivqsuf, 
           codemun, codearr, categorie, idrte, coterte, qualif, etat,
           ST_AsText(geog) as geog_text FROM "{}".aq_geobati_aq_adresses 
           WHERE ogc_fid = $1"#,
        schema
    ))
    .bind(base_id)
    .fetch_one(&pool)
    .await;

    // Cleanup
    cleanup_test_data_range(&pool, 1001000, 1001999)
        .await
        .expect("Failed to cleanup test data");

    // Assertions
    assert!(query_result.is_ok(), "Address query should succeed");
    let row = query_result.unwrap();
    assert_eq!(row.get::<i32, _>("ogc_fid"), base_id);
    assert_eq!(row.get::<Option<String>, _>("idadr"), Some(address_id));
    assert_eq!(
        row.get::<Option<String>, _>("version"),
        Some("2024.1".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("statut"),
        Some("ACT".to_string())
    );
    assert_eq!(row.get::<Option<i32>, _>("nocivq"), Some(123));
    assert_eq!(
        row.get::<Option<String>, _>("nocivqsuf"),
        Some("A".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("codemun"),
        Some("66023".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("codearr"),
        Some("66023".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("categorie"),
        Some("RES".to_string())
    );
    assert_eq!(row.get::<Option<String>, _>("idrte"), Some(route_id));
    assert_eq!(
        row.get::<Option<String>, _>("coterte"),
        Some("G".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("qualif"),
        Some("1".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("etat"),
        Some("ACTIF".to_string())
    );

    let geog_text = row.get::<Option<String>, _>("geog_text");
    assert!(geog_text.is_some());
    assert!(geog_text.unwrap().starts_with("POINT"));

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for addresses test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec units table
#[tokio::test]
async fn test_adresses_quebec_units_basic_operations() {
    skip_if_no_integration_tests!();

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting units basic operations test");

    // Use unique ID range: 1002000-1002999
    let base_id = 1002001;
    let route_base_id = 1002001;
    let address_base_id = 1002001;

    // First insert route and address (required for foreign key)
    let route_id = insert_test_route(&pool, route_base_id)
        .await
        .expect("Failed to insert test route");

    let address_id = insert_test_address(&pool, address_base_id, &route_id)
        .await
        .expect("Failed to insert test address");

    // Test unit insertion
    let unit_id_str = insert_test_unit(&pool, base_id, &address_id)
        .await
        .expect("Failed to insert test unit");

    // Test unit query
    let query_result = sqlx::query(&format!(
        r#"SELECT ogc_fid, idunite, version, statut, numunite, suffunite, 
           idadr, typeunite, ST_AsText(geog) as geog_text 
           FROM "{}".aq_geobati_aq_unites WHERE ogc_fid = $1"#,
        schema
    ))
    .bind(base_id)
    .fetch_one(&pool)
    .await;

    // Cleanup
    cleanup_test_data_range(&pool, 1002000, 1002999)
        .await
        .expect("Failed to cleanup test data");

    // Assertions
    assert!(query_result.is_ok(), "Unit query should succeed");
    let row = query_result.unwrap();
    assert_eq!(row.get::<i32, _>("ogc_fid"), base_id);
    assert_eq!(row.get::<Option<String>, _>("idunite"), Some(unit_id_str));
    assert_eq!(
        row.get::<Option<String>, _>("version"),
        Some("2024.1".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("statut"),
        Some("ACT".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("numunite"),
        Some("101".to_string())
    );
    assert_eq!(
        row.get::<Option<String>, _>("suffunite"),
        Some("A".to_string())
    );
    assert_eq!(row.get::<Option<String>, _>("idadr"), Some(address_id));
    assert_eq!(
        row.get::<Option<String>, _>("typeunite"),
        Some("LOGEMENT".to_string())
    );

    let geog_text = row.get::<Option<String>, _>("geog_text");
    assert!(geog_text.is_some());
    assert!(geog_text.unwrap().starts_with("POINT"));

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for units test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec postal code points table
#[tokio::test]
async fn test_adresses_quebec_postal_code_points_basic_operations() {
    skip_if_no_integration_tests!();

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting postal code points basic operations test");

    // Use unique ID range: 1003000-1003999
    let base_id = 1003001;

    // Test postal code point insertion
    let postal_code = insert_test_postal_code_point(&pool, base_id)
        .await
        .expect("Failed to insert test postal code point");

    // Test postal code point query
    let query_result = sqlx::query(&format!(
        r#"SELECT ogc_fid, idcodpos, version, codpos, nbadr, 
           ST_AsText(geog) as geog_text FROM "{}".aq_geo_aq_codes_postaux 
           WHERE ogc_fid = $1"#,
        schema
    ))
    .bind(base_id)
    .fetch_one(&pool)
    .await;

    // Cleanup
    cleanup_test_data_range(&pool, base_id, base_id + 999)
        .await
        .expect("Failed to cleanup test data");

    // Assertions
    assert!(
        query_result.is_ok(),
        "Postal code point query should succeed"
    );
    let row = query_result.unwrap();
    assert_eq!(row.get::<i32, _>("ogc_fid"), base_id);
    assert_eq!(
        row.get::<Option<String>, _>("version"),
        Some("2024.1".to_string())
    );
    assert_eq!(row.get::<Option<String>, _>("codpos"), Some(postal_code));
    assert_eq!(row.get::<Option<i32>, _>("nbadr"), Some(1));

    let geog_text = row.get::<Option<String>, _>("geog_text");
    assert!(geog_text.is_some());
    assert!(geog_text.unwrap().starts_with("POINT"));

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for postal code points test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec join tables (lots and postal codes)
#[tokio::test]
async fn test_adresses_quebec_join_tables_operations() {
    skip_if_no_integration_tests!();

    // Use unique ID range: 1004000-1004999
    let base_id = 1004001;
    let route_base_id = 1004001;
    let address_base_id = 1004001;
    let unit_base_id = 1004001;

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting join tables test");

    // Ensure cleanup runs even if test fails
    let test_result = async {
        // First insert route, address, and unit
        let route_id = insert_test_route(&pool, route_base_id).await?;
        let address_id = insert_test_address(&pool, address_base_id, &route_id).await?;
        let unit_id = insert_test_unit(&pool, unit_base_id, &address_id).await?;

        // Test lot-address join table insertion
        sqlx::query(&format!(
            r#"INSERT INTO "{}".aq_geobati_aq_nolot_adresses 
               (ogc_fid, version, nolot, idadr, idunite)
               VALUES ($1, $2, $3, $4, $5)"#,
            schema
        ))
        .bind(base_id)
        .bind("2024.1")
        .bind("1234567")
        .bind(&address_id)
        .bind(&unit_id)
        .execute(&pool)
        .await?;

        // Test postal code-address join table insertion
        sqlx::query(&format!(
            r#"INSERT INTO "{}".aq_geobati_aq_cp_adresses 
               (ogc_fid, version, statut, datemodif, codpos, idadr, idunite)
               VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
            schema
        ))
        .bind(base_id + 1)
        .bind("2024.1")
        .bind("ACT")
        .bind(NaiveDate::from_ymd_opt(2024, 1, 15).unwrap())
        .bind("H3A1B2")
        .bind(&address_id)
        .bind(&unit_id)
        .execute(&pool)
        .await?;

        // Test lot-address join query
        let lot_row = sqlx::query(&format!(
            r#"SELECT ogc_fid, version, nolot, idadr, idunite 
               FROM "{}".aq_geobati_aq_nolot_adresses WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(base_id)
        .fetch_one(&pool)
        .await?;

        // Test postal code-address join query
        let postal_row = sqlx::query(&format!(
            r#"SELECT ogc_fid, version, statut, codpos, idadr, idunite 
               FROM "{}".aq_geobati_aq_cp_adresses WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(base_id + 1)
        .fetch_one(&pool)
        .await?;

        // Assertions for lot-address join
        assert_eq!(lot_row.get::<i32, _>("ogc_fid"), base_id);
        assert_eq!(
            lot_row.get::<Option<String>, _>("version"),
            Some("2024.1".to_string())
        );
        assert_eq!(
            lot_row.get::<Option<String>, _>("nolot"),
            Some("1234567".to_string())
        );
        assert_eq!(
            lot_row.get::<Option<String>, _>("idadr"),
            Some(address_id.clone())
        );
        assert_eq!(
            lot_row.get::<Option<String>, _>("idunite"),
            Some(unit_id.clone())
        );

        // Assertions for postal code-address join
        assert_eq!(postal_row.get::<i32, _>("ogc_fid"), base_id + 1);
        assert_eq!(
            postal_row.get::<Option<String>, _>("version"),
            Some("2024.1".to_string())
        );
        assert_eq!(
            postal_row.get::<Option<String>, _>("statut"),
            Some("ACT".to_string())
        );
        assert_eq!(
            postal_row.get::<Option<String>, _>("codpos"),
            Some("H3A1B2".to_string())
        );
        assert_eq!(
            postal_row.get::<Option<String>, _>("idadr"),
            Some(address_id.clone())
        );
        assert_eq!(
            postal_row.get::<Option<String>, _>("idunite"),
            Some(unit_id.clone())
        );

        Ok::<_, sqlx::Error>(())
    }
    .await;

    // Always run cleanup regardless of test result
    println!("🧹 Cleaning up join tables test data");
    let cleanup_result = cleanup_test_data_range(&pool, 1004000, 1004999).await;
    if let Err(e) = cleanup_result {
        println!("Warning: Cleanup failed: {}", e);
    }

    // Now check the test result
    if let Err(e) = test_result {
        panic!("Test failed: {}", e);
    }

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for join tables test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec geography operations and spatial queries
#[tokio::test]
async fn test_adresses_quebec_geography_operations() {
    skip_if_no_integration_tests!();

    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    // Use unique ID range: 1005000-1005999
    let route_base_id = 1005001;
    let address_base_id = 1005001;

    // Insert test data
    let route_id = insert_test_route(&pool, route_base_id)
        .await
        .expect("Failed to insert test route");

    let address_id = insert_test_address(&pool, address_base_id, &route_id)
        .await
        .expect("Failed to insert test address");

    // Test spatial query: find addresses within buffer of route
    let spatial_query_result = sqlx::query(&format!(
        r#"SELECT a.ogc_fid, a.idadr, r.idrte, r.gaodoreclg,
           ST_Distance(a.geog, r.geog) as distance_meters
           FROM "{}".aq_geobati_aq_adresses a
           JOIN "{}".aq_geo_aq_routes r ON a.idrte = r.idrte
           WHERE a.ogc_fid = $1 AND r.ogc_fid = $2
           AND ST_DWithin(a.geog, r.geog, 100)"#,
        schema, schema
    ))
    .bind(address_base_id)
    .bind(route_base_id)
    .fetch_one(&pool)
    .await;

    // Test geometry functions
    let geometry_functions_result = sqlx::query(&format!(
        r#"SELECT 
           ST_AsGeoJSON(geog) as geojson,
           ST_X(geog::geometry) as longitude,
           ST_Y(geog::geometry) as latitude,
           ST_SRID(geog::geometry) as srid
           FROM "{}".aq_geobati_aq_adresses WHERE ogc_fid = $1"#,
        schema
    ))
    .bind(address_base_id)
    .fetch_one(&pool)
    .await;

    // Cleanup
    cleanup_test_data_range(&pool, 1005000, 1005999)
        .await
        .expect("Failed to cleanup test data");

    // Assertions for spatial query
    assert!(spatial_query_result.is_ok(), "Spatial query should succeed");
    let spatial_row = spatial_query_result.unwrap();
    assert_eq!(spatial_row.get::<i32, _>("ogc_fid"), address_base_id);
    assert_eq!(
        spatial_row.get::<Option<String>, _>("idadr"),
        Some(address_id)
    );
    assert_eq!(
        spatial_row.get::<Option<String>, _>("idrte"),
        Some(route_id)
    );
    assert_eq!(
        spatial_row.get::<Option<String>, _>("gaodoreclg"),
        Some("Rue Test".to_string())
    );

    let distance = spatial_row.get::<Option<f64>, _>("distance_meters");
    assert!(distance.is_some());
    assert!(
        distance.unwrap() < 100.0,
        "Distance should be less than 100 meters"
    );

    // Assertions for geometry functions
    assert!(
        geometry_functions_result.is_ok(),
        "Geometry functions query should succeed"
    );
    let geom_row = geometry_functions_result.unwrap();

    let geojson = geom_row.get::<Option<String>, _>("geojson");
    assert!(geojson.is_some());
    assert!(geojson.unwrap().contains("Point"));

    let longitude = geom_row.get::<Option<f64>, _>("longitude");
    let latitude = geom_row.get::<Option<f64>, _>("latitude");
    assert!(longitude.is_some());
    assert!(latitude.is_some());
    assert!((longitude.unwrap() - (-73.5461)).abs() < 0.001);
    assert!((latitude.unwrap() - 45.5093).abs() < 0.001);

    let srid = geom_row.get::<Option<i32>, _>("srid");
    assert_eq!(srid, Some(4326));
}

/// Integration tests for Adresses Quebec query functions
#[tokio::test]
async fn test_adresses_quebec_query_functions() {
    skip_if_no_integration_tests!();

    // Use unique ID range: 1006000-1006999
    let route_base_id = 1006001;
    let address_base_id = 1006001;

    // Get a fresh pool for this test instead of using the shared pool
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting query functions test");

    // Ensure cleanup runs even if test fails
    let test_result = async {
        // Insert test route with municipality name "Montreal" and street name "Test"
        let route_id = insert_test_route(&pool, route_base_id).await?;

        // Update the route with specific municipality name and street name for testing
        sqlx::query(&format!(
            r#"UPDATE "{}".aq_geo_aq_routes 
            SET gamunnom = 'Montreal', drmunnom = 'Montreal',
                gaodoreclg = 'Rue Test', drodoreclg = 'Rue Test'
            WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(route_base_id)
        .execute(&pool)
        .await?;

        // Insert test address
        let _address_id = insert_test_address(&pool, address_base_id, &route_id).await?;

        // Update the address with specific civic number for testing
        sqlx::query(&format!(
            r#"UPDATE "{}".aq_geobati_aq_adresses 
            SET nocivq = 123
            WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(address_base_id)
        .execute(&pool)
        .await?;

        // Test search routes by municipality name
        let municipality_routes =
            fetch_aq_routes_by_municipality_code("Montreal", Some(10), Some(&pool)).await?;

        // Test search routes by street name
        let street_routes = search_aq_routes_by_name("Test", Some(10), Some(&pool)).await?;

        // Test fetch addresses by civic number and street name
        let addresses =
            fetch_aq_addresses_by_civic_and_street(123, "Test", Some(10), Some(&pool)).await?;

        // Assertions
        assert!(
            !municipality_routes.is_empty(),
            "Should find routes by municipality"
        );
        assert!(!street_routes.is_empty(), "Should find routes by name");
        assert!(
            !addresses.is_empty(),
            "Should find addresses by civic and street"
        );

        Ok::<_, sqlx::Error>(())
    }
    .await;

    // Clean up test data regardless of test result
    println!("🧹 Cleaning up query functions test data");
    let _ = cleanup_test_data_range(&pool, 1006000, 1006999).await;

    // Check test result
    if let Err(e) = test_result {
        panic!("Test failed: {}", e);
    }

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for query functions test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec spatial query functions
#[tokio::test]
async fn test_adresses_quebec_spatial_queries() {
    skip_if_no_integration_tests!();

    // Use unique ID range: 1007000-1007999
    let route_base_id = 1007001;
    let address_base_id = 1007001;

    // Get a shared pool for this test
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting spatial queries test");

    // Ensure cleanup runs even if test fails
    let test_result = async {
        // Insert test route
        let route_id = insert_test_route(&pool, route_base_id).await?;

        // Insert test address with known coordinates
        let _address_id = insert_test_address(&pool, address_base_id, &route_id).await?;

        // Update the address with specific coordinates for testing
        let test_longitude = -73.5461;
        let test_latitude = 45.5093;

        sqlx::query(&format!(
            r#"UPDATE "{}".aq_geobati_aq_adresses 
            SET geog = ST_GeogFromText($1)
            WHERE ogc_fid = $2"#,
            schema
        ))
        .bind(format!("POINT({} {})", test_longitude, test_latitude))
        .bind(address_base_id) // Use address_base_id as an integer, not address_id as a string
        .execute(&pool)
        .await?;

        // Test find addresses near point
        let nearby_addresses = find_aq_addresses_near_point(
            test_longitude,
            test_latitude,
            100.0, // 100 meters radius
            Some(10),
            Some(&pool),
        )
        .await?;

        // Assertions
        assert!(!nearby_addresses.is_empty(), "Should find nearby addresses");

        Ok::<_, sqlx::Error>(())
    }
    .await;

    // Clean up test data regardless of test result
    println!("🧹 Cleaning up spatial queries test data");
    let _ = cleanup_test_data_range(&pool, 1007000, 1007999).await;

    // Check test result
    if let Err(e) = test_result {
        panic!("Test failed: {}", e);
    }

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for spatial queries test");
    pool.close().await;
}

/// Integration tests for Adresses Quebec trigger functions that automatically populate street names
#[tokio::test]
async fn test_adresses_quebec_trigger_functions() {
    skip_if_no_integration_tests!();

    // Use unique ID range: 1008000-1008999
    let base_id = 1008001;

    // Get a fresh pool for this test
    let pool = backend::db::create_test_pool().await;
    let schema = get_schema();

    println!("🧪 Starting trigger functions test");

    // Ensure cleanup runs even if test fails
    let test_result = async {
        // Test 1: INSERT with trigger - verify trigger populates street_name_left and street_name_right
        println!("🧪 Testing INSERT trigger functionality");

        let route_id_str = format!("RTQ{:010}", base_id);

        // Insert route with specific street name components
        sqlx::query(&format!(
            r#"INSERT INTO "{}".aq_geo_aq_routes 
               (ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte, 
                gamunnom, drmunnom, 
                gaodogener, gaodoparti, gaodospeci, gaodoorien, gaododiscr,
                drodogener, drodoparti, drodospeci, drodoorien, drododiscr,
                gaminadr, gamaxadr, drminadr, drmaxadr, gestion, producteur, qualif, geog)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, 
               $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, 
               ST_GeogFromText('LINESTRING(-73.5456 45.5088, -73.5466 45.5098)'))"#,
            schema
        ))
        .bind(base_id)
        .bind(&route_id_str)
        .bind("2024.1")
        .bind(2500)
        .bind("VOIE URBAINE")
        .bind("COLLECTOR")
        .bind("BIDIRECTIONNEL")
        .bind("Montreal")
        .bind("Montreal")
        // Left side street name components
        .bind("Rue")           // gaodogener
        .bind("de la")         // gaodoparti
        .bind("Montagne")      // gaodospeci
        .bind("Nord")          // gaodoorien
        .bind("Ancien")        // gaododiscr
        // Right side street name components
        .bind("Avenue")        // drodogener
        .bind("du")            // drodoparti
        .bind("Parc")          // drodospeci
        .bind("Sud")           // drodoorien
        .bind("Nouveau")       // drododiscr
        .bind(1)
        .bind(999)
        .bind(2)
        .bind(998)
        .bind("MTQ")
        .bind("AQ")
        .bind("1")
        .execute(&pool)
        .await?;

        // Verify that the trigger automatically populated the street name columns
        let insert_result = sqlx::query(&format!(
            r#"SELECT street_name_left, street_name_right FROM "{}".aq_geo_aq_routes WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(base_id)
        .fetch_one(&pool)
        .await?;

        let street_name_left = insert_result.get::<Option<String>, _>("street_name_left");
        let street_name_right = insert_result.get::<Option<String>, _>("street_name_right");

        assert!(street_name_left.is_some(), "street_name_left should be populated by trigger");
        assert!(street_name_right.is_some(), "street_name_right should be populated by trigger");

        // Verify the constructed street names match expected format
        let expected_left = "Rue de la Montagne Nord (Ancien)";
        let expected_right = "Avenue du Parc Sud (Nouveau)";

        assert_eq!(
            street_name_left.as_ref().unwrap(),
            expected_left,
            "Left street name should be constructed correctly"
        );
        assert_eq!(
            street_name_right.as_ref().unwrap(),
            expected_right,
            "Right street name should be constructed correctly"
        );

        // Test 2: UPDATE with trigger - verify trigger updates street names when components change
        println!("🧪 Testing UPDATE trigger functionality");

        sqlx::query(&format!(
            r#"UPDATE "{}".aq_geo_aq_routes 
               SET gaodogener = 'Boulevard', gaodospeci = 'Laurent', gaododiscr = 'Modifié',
                   drodogener = 'Chemin', drodospeci = 'Pins', drododiscr = 'Changé'
               WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(base_id)
        .execute(&pool)
        .await?;

        // Verify that the trigger updated the street name columns
        let update_result = sqlx::query(&format!(
            r#"SELECT street_name_left, street_name_right FROM "{}".aq_geo_aq_routes WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(base_id)
        .fetch_one(&pool)
        .await?;

        let updated_left = update_result.get::<Option<String>, _>("street_name_left");
        let updated_right = update_result.get::<Option<String>, _>("street_name_right");

        let expected_updated_left = "Boulevard de la Laurent Nord (Modifié)";
        let expected_updated_right = "Chemin du Pins Sud (Changé)";

        assert_eq!(
            updated_left.as_ref().unwrap(),
            expected_updated_left,
            "Left street name should be updated by trigger"
        );
        assert_eq!(
            updated_right.as_ref().unwrap(),
            expected_updated_right,
            "Right street name should be updated by trigger"
        );

        // Test 3: NULL/empty handling - verify trigger handles null and empty values correctly
        println!("🧪 Testing NULL/empty value handling");

        let null_test_id = base_id + 1;
        let null_route_id_str = format!("RTQ{:010}", null_test_id);

        // Insert route with some NULL and empty values
        sqlx::query(&format!(
            r#"INSERT INTO "{}".aq_geo_aq_routes 
               (ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte,
                gamunnom, drmunnom,
                gaodogener, gaodoparti, gaodospeci, gaodoorien, gaododiscr,
                drodogener, drodoparti, drodospeci, drodoorien, drododiscr,
                gaminadr, gamaxadr, drminadr, drmaxadr, gestion, producteur, qualif, geog)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14,
               $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26,
               ST_GeogFromText('LINESTRING(-73.5456 45.5088, -73.5466 45.5098)'))"#,
            schema
        ))
        .bind(null_test_id)
        .bind(&null_route_id_str)
        .bind("2024.1")
        .bind(2500)
        .bind("VOIE URBAINE")
        .bind("COLLECTOR")
        .bind("BIDIRECTIONNEL")
        .bind("Montreal")
        .bind("Montreal")
        // Left side - mix of NULL and values
        .bind("Rue")           // gaodogener
        .bind(None::<String>)  // gaodoparti - NULL
        .bind("Test")          // gaodospeci
        .bind("")              // gaodoorien - empty string
        .bind(None::<String>)  // gaododiscr - NULL
        // Right side - only generic
        .bind("Avenue")        // drodogener
        .bind("")              // drodoparti - empty
        .bind("")              // drodospeci - empty
        .bind("")              // drodoorien - empty
        .bind("")              // drododiscr - empty
        .bind(1)
        .bind(999)
        .bind(2)
        .bind(998)
        .bind("MTQ")
        .bind("AQ")
        .bind("1")
        .execute(&pool)
        .await?;

        // Verify NULL handling
        let null_result = sqlx::query(&format!(
            r#"SELECT street_name_left, street_name_right FROM "{}".aq_geo_aq_routes WHERE ogc_fid = $1"#,
            schema
        ))
        .bind(null_test_id)
        .fetch_one(&pool)
        .await?;

        let null_left = null_result.get::<Option<String>, _>("street_name_left");
        let null_right = null_result.get::<Option<String>, _>("street_name_right");

        // Expected: only non-empty values are included, properly trimmed
        let expected_null_left = "Rue Test";
        let expected_null_right = "Avenue";

        assert_eq!(
            null_left.as_ref().unwrap(),
            expected_null_left,
            "Left street name should handle NULL/empty values correctly"
        );
        assert_eq!(
            null_right.as_ref().unwrap(),
            expected_null_right,
            "Right street name should handle NULL/empty values correctly"
        );

        println!("✅ All trigger function tests passed");
        Ok::<_, sqlx::Error>(())
    }
    .await;

    // Clean up test data regardless of test result
    println!("🧹 Cleaning up trigger functions test data");
    let _ = cleanup_test_data_range(&pool, 1008000, 1008999).await;

    // Check test result
    if let Err(e) = test_result {
        panic!("Trigger functions test failed: {}", e);
    }

    // Explicitly close the pool to release resources
    println!("🔌 Closing connection pool for trigger functions test");
    pool.close().await;
}
