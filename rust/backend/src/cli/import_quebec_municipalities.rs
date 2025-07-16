use crate::db::get_shared_pool;
use crate::db::quebec_municipalities::connection::{
    get_boroughs_table, get_mrcs_table, get_municipalities_table, get_schema,
};
use crate::db::quebec_municipalities::mappers::{
    create_mrc_lookup, create_municipality_lookup, map_borough_csv_to_db, map_mrc_csv_to_db,
    map_municipality_csv_to_db,
};
use anyhow::{Context, Result};
use colored::Colorize;
use csv::ReaderBuilder;
use indicatif::{ProgressBar, ProgressStyle};
use shared::types::quebec_municipalities::{
    BoroughCsvRecord, DbBoroughRecord, DbMrcRecord, DbMunicipalityRecord, MrcCsvRecord,
    MunicipalityCsvRecord,
};
use sqlx::{Pool, Postgres, Transaction};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::Duration;

pub struct ImportQuebecMunicipalitiesOptions {
    pub mrcs_file: Option<String>,
    pub municipalities_file: Option<String>,
    pub boroughs_file: Option<String>,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
    pub link_geography: bool,
}

/// Main import function for Quebec municipalities with proper foreign key handling
pub async fn import_quebec_municipalities(
    options: ImportQuebecMunicipalitiesOptions,
) -> Result<()> {
    let batch_size = options.batch_size;
    let dry_run = options.dry_run;
    let truncate = options.truncate;
    let skip_db = options.skip_db;
    let link_geography = options.link_geography;

    // Get schema and table names from environment
    let schema = get_schema().to_string();
    let mrcs_table = get_mrcs_table().to_string();
    let municipalities_table = get_municipalities_table().to_string();
    let boroughs_table = get_boroughs_table().to_string();

    println!("Using tables:");
    println!("  MRCs: {}.{}", schema, mrcs_table);
    println!("  Municipalities: {}.{}", schema, municipalities_table);
    println!("  Boroughs: {}.{}", schema, boroughs_table);

    // Get database connection if not skipping DB operations
    let mut db_pool = None;

    if !skip_db {
        println!("Establishing database connection...");
        let pool = get_shared_pool(None).await;

        // Test database connection
        test_database_connection(&pool).await?;

        // Verify tables exist
        verify_tables_exist(
            &pool,
            &schema,
            &mrcs_table,
            &municipalities_table,
            &boroughs_table,
        )
        .await?;

        // Truncate tables if requested (in reverse order due to foreign keys)
        if truncate && !dry_run {
            truncate_tables(
                &pool,
                &schema,
                &boroughs_table,
                &municipalities_table,
                &mrcs_table,
            )
            .await?;
        }

        db_pool = Some(pool);
    } else {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
    }

    // CRITICAL: Import in this exact order to avoid foreign key constraint failures:
    // 1. MRCs (no dependencies)
    // 2. Municipalities (depend on MRCs via mrc_id foreign key)
    // 3. Boroughs (depend on Municipalities via municipality_id foreign key)

    // 1. Import MRCs
    if let Some(mrcs_file) = &options.mrcs_file {
        println!("\n{}", "Step 1: Importing MRCs...".blue().bold());
        import_mrcs(
            mrcs_file,
            batch_size,
            dry_run,
            &schema,
            &mrcs_table,
            db_pool.as_ref(),
        )
        .await?;
    }

    // 2. Import Municipalities (requires MRCs to be loaded first for foreign keys)
    if let Some(municipalities_file) = &options.municipalities_file {
        println!("\n{}", "Step 2: Importing Municipalities...".blue().bold());
        import_municipalities(
            municipalities_file,
            batch_size,
            dry_run,
            &schema,
            &municipalities_table,
            db_pool.as_ref(),
        )
        .await?;
    }

    // 3. Import Boroughs (requires Municipalities to be loaded first for foreign keys)
    if let Some(boroughs_file) = &options.boroughs_file {
        println!("\n{}", "Step 3: Importing Boroughs...".blue().bold());
        import_boroughs(
            boroughs_file,
            batch_size,
            dry_run,
            &schema,
            &boroughs_table,
            db_pool.as_ref(),
        )
        .await?;
    }

    // 4. Link geography data if requested
    if link_geography && !dry_run && !skip_db {
        if let Some(pool) = db_pool {
            println!("\n{}", "Step 4: Linking geography data...".blue().bold());
            link_geography_data(
                &pool,
                &schema,
                &mrcs_table,
                &municipalities_table,
                &boroughs_table,
            )
            .await?;
        }
    }

    println!(
        "\n{}",
        "Quebec municipalities import completed successfully!"
            .green()
            .bold()
    );
    Ok(())
}

async fn test_database_connection(pool: &Pool<Postgres>) -> Result<()> {
    println!("Testing database connection...");
    match tokio::time::timeout(
        Duration::from_secs(5),
        sqlx::query("SELECT 1").execute(pool),
    )
    .await
    {
        Ok(Ok(_)) => {
            println!("Database connection test successful");
            Ok(())
        }
        Ok(Err(e)) => {
            let err = format!("Database connection test failed: {}", e);
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
        Err(_) => {
            let err = "Database connection test timed out after 5 seconds".to_string();
            println!("{}", err.red());
            Err(anyhow::anyhow!(err))
        }
    }
}

async fn verify_tables_exist(
    pool: &Pool<Postgres>,
    schema: &str,
    mrcs_table: &str,
    municipalities_table: &str,
    boroughs_table: &str,
) -> Result<()> {
    let tables = vec![
        (mrcs_table, "MRCs"),
        (municipalities_table, "Municipalities"),
        (boroughs_table, "Boroughs"),
    ];

    for (table_name, display_name) in tables {
        println!("Checking if {} table exists...", display_name);

        let query = format!(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = '{}' AND table_name = '{}'",
            schema, table_name
        );

        match sqlx::query_scalar::<_, i64>(&query).fetch_one(pool).await {
            Ok(count) => {
                if count > 0 {
                    println!("✓ {} table exists", display_name);
                } else {
                    let err = format!(
                        "{} table {}.{} does not exist",
                        display_name, schema, table_name
                    );
                    println!("{}", err.red());
                    return Err(anyhow::anyhow!(err));
                }
            }
            Err(e) => {
                let err = format!("Failed to check if {} table exists: {}", display_name, e);
                println!("{}", err.red());
                return Err(anyhow::anyhow!(err));
            }
        }
    }

    Ok(())
}

async fn truncate_tables(
    pool: &Pool<Postgres>,
    schema: &str,
    boroughs_table: &str,
    municipalities_table: &str,
    mrcs_table: &str,
) -> Result<()> {
    // Truncate in reverse order due to foreign key constraints
    let tables = vec![
        (boroughs_table, "Boroughs"),
        (municipalities_table, "Municipalities"),
        (mrcs_table, "MRCs"),
    ];

    for (table_name, display_name) in tables {
        println!("{}", format!("Truncating {} table...", display_name).red());

        let query = format!("TRUNCATE TABLE \"{}\".\"{}\" CASCADE", schema, table_name);

        match sqlx::query(&query).execute(pool).await {
            Ok(_) => println!("✓ {} table truncated", display_name),
            Err(e) => {
                let err = format!("Failed to truncate {} table: {}", display_name, e);
                println!("{}", err.red());
                return Err(anyhow::anyhow!(err));
            }
        }
    }

    Ok(())
}

async fn import_mrcs(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    schema: &str,
    table_name: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<()> {
    if !Path::new(file_path).exists() {
        let err = format!("MRCs file not found: {}", file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    let total_lines = count_lines(file_path)?;
    let progress_bar = create_progress_bar(total_lines, "MRCs");

    let (processed, inserted) = process_mrcs_csv(
        file_path,
        batch_size,
        Some(progress_bar.clone()),
        dry_run,
        table_name,
        schema,
        pool,
    )
    .await?;

    progress_bar.finish_with_message(format!(
        "MRCs import completed: {} processed, {} inserted",
        processed, inserted
    ));

    Ok(())
}

async fn import_municipalities(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    schema: &str,
    table_name: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<()> {
    if !Path::new(file_path).exists() {
        let err = format!("Municipalities file not found: {}", file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    let total_lines = count_lines(file_path)?;
    let progress_bar = create_progress_bar(total_lines, "Municipalities");

    let (processed, inserted) = process_municipalities_csv(
        file_path,
        batch_size,
        Some(progress_bar.clone()),
        dry_run,
        table_name,
        schema,
        pool,
    )
    .await?;

    progress_bar.finish_with_message(format!(
        "Municipalities import completed: {} processed, {} inserted",
        processed, inserted
    ));

    Ok(())
}

async fn import_boroughs(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    schema: &str,
    table_name: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<()> {
    if !Path::new(file_path).exists() {
        let err = format!("Boroughs file not found: {}", file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    let total_lines = count_lines(file_path)?;
    let progress_bar = create_progress_bar(total_lines, "Boroughs");

    let (processed, inserted) = process_boroughs_csv(
        file_path,
        batch_size,
        Some(progress_bar.clone()),
        dry_run,
        table_name,
        schema,
        pool,
    )
    .await?;

    progress_bar.finish_with_message(format!(
        "Boroughs import completed: {} processed, {} inserted",
        processed, inserted
    ));

    Ok(())
}

async fn process_mrcs_csv(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let file = File::open(file_path).context("Failed to open MRCs CSV file")?;
    let reader = BufReader::new(file);
    let mut csv_reader = ReaderBuilder::new().has_headers(true).from_reader(reader);

    // Begin transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(p.begin().await.context("Failed to start transaction")?)
        } else {
            None
        }
    } else {
        None
    };

    let mut records_batch: Vec<DbMrcRecord> = Vec::with_capacity(batch_size);
    let mut processed_count = 0usize;
    let mut inserted_count = 0usize;

    for (row_num, result) in csv_reader.deserialize().enumerate() {
        match result {
            Ok(csv_record) => {
                let csv_record: MrcCsvRecord = csv_record;
                let db_record = map_mrc_csv_to_db(csv_record);
                records_batch.push(db_record);
            }
            Err(e) => {
                println!(
                    "ERROR: Failed to parse CSV record at row {}: {}",
                    row_num + 1,
                    e
                );
                return Err(anyhow::anyhow!(
                    "Failed to parse MRC CSV record at row {}: {}",
                    row_num + 1,
                    e
                ));
            }
        }

        if records_batch.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    match insert_mrcs_batch(&mut records_batch, table_name, schema, tx).await {
                        Ok(count) => {
                            inserted_count += count;
                        }
                        Err(e) => {
                            println!("ERROR: Failed to insert MRC batch: {}", e);
                            return Err(e);
                        }
                    }
                }
            }
            processed_count += records_batch.len();
            records_batch.clear();

            if let Some(pb) = &progress_bar {
                pb.inc(batch_size as u64);
            }
        }
    }

    // Process remaining records
    if !records_batch.is_empty() {
        if let Some(tx) = transaction.as_mut() {
            if !dry_run {
                match insert_mrcs_batch(&mut records_batch, table_name, schema, tx).await {
                    Ok(count) => {
                        inserted_count += count;
                    }
                    Err(e) => {
                        println!("ERROR: Failed to insert final MRC batch: {}", e);
                        return Err(e);
                    }
                }
            }
        }
        processed_count += records_batch.len();

        if let Some(pb) = &progress_bar {
            pb.inc(records_batch.len() as u64);
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    Ok((processed_count, inserted_count))
}

async fn process_municipalities_csv(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let file = File::open(file_path).context("Failed to open Municipalities CSV file")?;
    let reader = BufReader::new(file);
    let mut csv_reader = ReaderBuilder::new().has_headers(true).from_reader(reader);

    // Create MRC lookup if we have a database connection
    let mrc_lookup = if let Some(pool) = pool {
        // Get MRCs table name (municipalities function has municipalities table, need MRCs table)
        let mrc_table = get_mrcs_table();
        create_mrc_lookup(pool, schema, mrc_table)
            .await
            .context("Failed to create MRC lookup")?
    } else {
        HashMap::new()
    };

    // Begin transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(p.begin().await.context("Failed to start transaction")?)
        } else {
            None
        }
    } else {
        None
    };

    let mut records_batch: Vec<DbMunicipalityRecord> = Vec::with_capacity(batch_size);
    let mut processed_count = 0usize;
    let mut inserted_count = 0usize;

    for result in csv_reader.deserialize() {
        let csv_record: MunicipalityCsvRecord =
            result.context("Failed to parse Municipality CSV record")?;
        let db_record = map_municipality_csv_to_db(csv_record, &mrc_lookup);
        records_batch.push(db_record);

        if records_batch.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    inserted_count +=
                        insert_municipalities_batch(&mut records_batch, table_name, schema, tx)
                            .await?;
                }
            }
            processed_count += records_batch.len();
            records_batch.clear();

            if let Some(pb) = &progress_bar {
                pb.inc(batch_size as u64);
            }
        }
    }

    // Process remaining records
    if !records_batch.is_empty() {
        if let Some(tx) = transaction.as_mut() {
            if !dry_run {
                inserted_count +=
                    insert_municipalities_batch(&mut records_batch, table_name, schema, tx).await?;
            }
        }
        processed_count += records_batch.len();

        if let Some(pb) = &progress_bar {
            pb.inc(records_batch.len() as u64);
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    Ok((processed_count, inserted_count))
}

async fn process_boroughs_csv(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    let file = File::open(file_path).context("Failed to open Boroughs CSV file")?;
    let reader = BufReader::new(file);
    let mut csv_reader = ReaderBuilder::new().has_headers(true).from_reader(reader);

    // Create municipality lookup if we have a database connection
    let municipality_lookup = if let Some(pool) = pool {
        // Get municipalities table name (we're in the boroughs function, need municipalities table)
        let mun_table = get_municipalities_table();
        create_municipality_lookup(pool, schema, mun_table)
            .await
            .context("Failed to create Municipality lookup")?
    } else {
        HashMap::new()
    };

    // Begin transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(p.begin().await.context("Failed to start transaction")?)
        } else {
            None
        }
    } else {
        None
    };

    let mut records_batch: Vec<DbBoroughRecord> = Vec::with_capacity(batch_size);
    let mut processed_count = 0usize;
    let mut inserted_count = 0usize;

    for result in csv_reader.deserialize() {
        let csv_record: BoroughCsvRecord = result.context("Failed to parse Borough CSV record")?;
        let db_record = map_borough_csv_to_db(csv_record, &municipality_lookup);
        records_batch.push(db_record);

        if records_batch.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    inserted_count +=
                        insert_boroughs_batch(&mut records_batch, table_name, schema, tx).await?;
                }
            }
            processed_count += records_batch.len();
            records_batch.clear();

            if let Some(pb) = &progress_bar {
                pb.inc(batch_size as u64);
            }
        }
    }

    // Process remaining records
    if !records_batch.is_empty() {
        if let Some(tx) = transaction.as_mut() {
            if !dry_run {
                inserted_count +=
                    insert_boroughs_batch(&mut records_batch, table_name, schema, tx).await?;
            }
        }
        processed_count += records_batch.len();

        if let Some(pb) = &progress_bar {
            pb.inc(records_batch.len() as u64);
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    Ok((processed_count, inserted_count))
}

// Implement insert batch functions for each table type...
async fn insert_mrcs_batch(
    records: &mut Vec<DbMrcRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Generate bulk insert query for MRCs
    let insert_query = format!(
        r#"INSERT INTO "{}"."{}" (
            code, name, physical_address_line1, physical_address_line2,
            postal_address_line1, postal_address_line2, postal_code, phone, fax,
            email, website, constitution_date, population, region, designation_code,
            designation_description, total_area, terrestrial_area, president, prefect,
            treasurer, secretary_treasurer, planning_manager, urban_planning_manager
        ) VALUES "#,
        schema, table_name
    );

    // Build values part with date casting
    let mut values = Vec::new();
    let mut param_index = 1;

    for _ in records.iter() {
        let value_clause = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, NULLIF(${},'')::date, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${})",
            param_index,
            param_index + 1,
            param_index + 2,
            param_index + 3,
            param_index + 4,
            param_index + 5,
            param_index + 6,
            param_index + 7,
            param_index + 8,
            param_index + 9,
            param_index + 10,
            param_index + 11,
            param_index + 12,
            param_index + 13,
            param_index + 14,
            param_index + 15,
            param_index + 16,
            param_index + 17,
            param_index + 18,
            param_index + 19,
            param_index + 20,
            param_index + 21,
            param_index + 22,
            param_index + 23
        );
        values.push(value_clause);
        param_index += 24;
    }

    let full_query = format!("{} {}", insert_query, values.join(", "));
    let mut query = sqlx::query(&full_query);

    // Bind all parameters
    for (_, record) in records.iter().enumerate() {
        query = query
            .bind(&record.code)
            .bind(&record.name)
            .bind(&record.physical_address_line1)
            .bind(&record.physical_address_line2)
            .bind(&record.postal_address_line1)
            .bind(&record.postal_address_line2)
            .bind(&record.postal_code)
            .bind(&record.phone)
            .bind(&record.fax)
            .bind(&record.email)
            .bind(&record.website)
            .bind(record.constitution_date.clone())
            .bind(record.population)
            .bind(&record.region)
            .bind(&record.designation_code)
            .bind(&record.designation_description)
            .bind(record.total_area)
            .bind(record.terrestrial_area)
            .bind(&record.president)
            .bind(&record.prefect)
            .bind(&record.treasurer)
            .bind(&record.secretary_treasurer)
            .bind(&record.planning_manager)
            .bind(&record.urban_planning_manager);
    }

    let result = query.execute(&mut **transaction).await.map_err(|e| {
        println!("ERROR: Database insert failed: {}", e);
        println!(
            "ERROR: Query was: {}",
            &full_query[..std::cmp::min(500, full_query.len())]
        );
        anyhow::anyhow!("Failed to execute MRCs insert: {}", e)
    })?;

    let rows_affected = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(rows_affected)
}

// Similar implementations for municipalities and boroughs...
async fn insert_municipalities_batch(
    records: &mut Vec<DbMunicipalityRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // For simplicity, use individual inserts for municipalities (has many more fields)
    let mut inserted = 0;

    for (i, record) in records.iter().enumerate() {
        let insert_query = format!(
            "INSERT INTO \"{}\".\"{}\" (
                code, code_int, name, physical_address_line1, physical_address_line2,
                postal_address_line1, postal_address_line2, postal_code, email, website,
                phone, fax, designation_code, designation, demonym, administrative_region,
                census_division, mrc, mrc_id, regional_administration, outside_aboriginal_mrc,
                constitution_date, regime_change_date, area_km2, decreed_population,
                next_election_date, election_type, election_type_description, election_mode,
                election_mode_description, territorial_division, metropolitan_community,
                constituencies, terrestrial_area, mayor, councillors, director_general,
                public_security_director, treasurer, clerk, secretary_treasurer, police_director,
                fire_director, recreation_director, public_works_director, emergency_coordinator,
                urban_planning_manager, communications_director, permits_manager, building_inspector
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10,
                $11, $12, $13, $14, $15, $16, $17, $18, $19, $20,
                $21, NULLIF($22,'')::date, NULLIF($23,'')::date, $24, $25,
                NULLIF($26,'')::date, $27, $28, $29, $30, $31, $32, $33, $34, $35,
                $36, $37, $38, $39, $40, $41, $42, $43, $44, $45,
                $46, $47, $48, $49, $50
            )",
            schema, table_name
        );

        let result = sqlx::query(&insert_query)
            .bind(&record.code)
            .bind(record.code_int)
            .bind(&record.name)
            .bind(&record.physical_address_line1)
            .bind(&record.physical_address_line2)
            .bind(&record.postal_address_line1)
            .bind(&record.postal_address_line2)
            .bind(&record.postal_code)
            .bind(&record.email)
            .bind(&record.website)
            .bind(&record.phone)
            .bind(&record.fax)
            .bind(&record.designation_code)
            .bind(&record.designation)
            .bind(&record.demonym)
            .bind(&record.administrative_region)
            .bind(&record.census_division)
            .bind(&record.mrc)
            .bind(record.mrc_id)
            .bind(&record.regional_administration)
            .bind(&record.outside_aboriginal_mrc)
            .bind(record.constitution_date.clone())
            .bind(record.regime_change_date.clone())
            .bind(record.area_km2)
            .bind(record.decreed_population)
            .bind(record.next_election_date.clone())
            .bind(&record.election_type)
            .bind(&record.election_type_description)
            .bind(&record.election_mode)
            .bind(&record.election_mode_description)
            .bind(&record.territorial_division)
            .bind(&record.metropolitan_community)
            .bind(&record.constituencies)
            .bind(record.terrestrial_area)
            .bind(&record.mayor)
            .bind(&record.councillors)
            .bind(&record.director_general)
            .bind(&record.public_security_director)
            .bind(&record.treasurer)
            .bind(&record.clerk)
            .bind(&record.secretary_treasurer)
            .bind(&record.police_director)
            .bind(&record.fire_director)
            .bind(&record.recreation_director)
            .bind(&record.public_works_director)
            .bind(&record.emergency_coordinator)
            .bind(&record.urban_planning_manager)
            .bind(&record.communications_director)
            .bind(&record.permits_manager)
            .bind(&record.building_inspector)
            .execute(&mut **transaction)
            .await
            .map_err(|e| {
                println!(
                    "ERROR: Municipality insert failed for record {}: {}",
                    i + 1,
                    e
                );
                println!("ERROR: Record code: {}, name: {}", record.code, record.name);
                anyhow::anyhow!("Failed to execute municipality insert: {}", e)
            })?;

        inserted += result.rows_affected() as usize;
    }

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

async fn insert_boroughs_batch(
    records: &mut Vec<DbBoroughRecord>,
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    let mut inserted = 0;

    for record in records.iter() {
        let result = sqlx::query(&format!(
            r#"INSERT INTO "{}"."{}" (
                code, name, municipality_name, municipality_code, municipality_id,
                physical_address_line1, physical_address_line2, postal_address_line1, postal_address_line2,
                postal_code, phone, fax, email, region, mrc, outside_aboriginal_mrc,
                metropolitan_community, demonym, website, constitution_date, election_date,
                president, director, councillors
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, NULLIF($20,'')::date, NULLIF($21,'')::date, $22, $23, $24
            )"#,
            schema, table_name
        ))
        .bind(&record.code)
        .bind(&record.name)
        .bind(&record.municipality_name)
        .bind(&record.municipality_code)
        .bind(record.municipality_id)
        .bind(&record.physical_address_line1)
        .bind(&record.physical_address_line2)
        .bind(&record.postal_address_line1)
        .bind(&record.postal_address_line2)
        .bind(&record.postal_code)
        .bind(&record.phone)
        .bind(&record.fax)
        .bind(&record.email)
        .bind(&record.region)
        .bind(&record.mrc)
        .bind(&record.outside_aboriginal_mrc)
        .bind(&record.metropolitan_community)
        .bind(&record.demonym)
        .bind(&record.website)
        .bind(record.constitution_date.clone())
        .bind(record.election_date.clone())
        .bind(&record.president)
        .bind(&record.director)
        .bind(&record.councillors)
        .execute(&mut **transaction)
        .await
        .context("Failed to execute borough insert")?;

        inserted += result.rows_affected() as usize;
    }

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

async fn link_geography_data(
    pool: &Pool<Postgres>,
    schema: &str,
    mrcs_table: &str,
    municipalities_table: &str,
    boroughs_table: &str,
) -> Result<()> {
    println!("Linking municipalities with geography data...");

    // Link municipalities geometry
    let municipalities_query = format!(
        r#"UPDATE "{}"."{}" m
        SET geog = g.geom
        FROM "{}".munic_s g
        WHERE m.code = g.mus_co_geo::text"#,
        schema, municipalities_table, schema
    );

    let municipalities_result = sqlx::query(&municipalities_query)
        .execute(pool)
        .await
        .context("Failed to link municipalities geography")?;

    println!(
        "✓ Linked {} municipalities with geography data",
        municipalities_result.rows_affected()
    );

    println!("Linking arrondissements with geography data...");

    // Link arrondissements geometry
    let arrondissements_query = format!(
        r#"UPDATE "{}"."{}" a
        SET geog = g.geom
        FROM "{}".arron_s g
        WHERE a.code = g.ars_co_arr::text"#,
        schema, boroughs_table, schema
    );

    let arrondissements_result = sqlx::query(&arrondissements_query)
        .execute(pool)
        .await
        .context("Failed to link arrondissements geography")?;

    println!(
        "✓ Linked {} arrondissements with geography data",
        arrondissements_result.rows_affected()
    );

    println!("Linking MRCs with geography data...");

    // Link MRCs geometry
    let mrcs_query = format!(
        r#"UPDATE "{}"."{}" m
        SET geog = g.geom
        FROM "{}".mrc_s g
        WHERE m.name = g.mrs_nm_mrc::text"#,
        schema, mrcs_table, schema
    );

    let mrcs_result = sqlx::query(&mrcs_query)
        .execute(pool)
        .await
        .context("Failed to link MRCs geography")?;

    println!(
        "✓ Linked {} MRCs with geography data",
        mrcs_result.rows_affected()
    );

    // Special case: Handle MRC name mismatch "Des Chenaux" -> "Les Chenaux"
    println!("Handling special case: Des Chenaux -> Les Chenaux...");

    let special_case_query = format!(
        r#"UPDATE "{}"."{}" m
        SET geog = g.geom
        FROM "{}".mrc_s g
        WHERE m.name = 'Des Chenaux' AND g.mrs_nm_mrc = 'Les Chenaux'"#,
        schema, mrcs_table, schema
    );

    let special_case_result = sqlx::query(&special_case_query)
        .execute(pool)
        .await
        .context("Failed to link Des Chenaux MRC geography")?;

    if special_case_result.rows_affected() > 0 {
        println!(
            "✓ Linked Des Chenaux MRC with Les Chenaux geography data ({} rows)",
            special_case_result.rows_affected()
        );
    }

    println!(
        "{}",
        "Geography linking completed successfully!".green().bold()
    );

    Ok(())
}

fn count_lines(file_path: &str) -> Result<u64> {
    use std::io::{BufRead, BufReader};

    let file = File::open(file_path).context("Failed to open file for line counting")?;
    let reader = BufReader::new(file);
    let count = reader.lines().count() as u64;

    // Subtract 1 for header line
    Ok(count.saturating_sub(1))
}

fn create_progress_bar(total_lines: u64, entity_type: &str) -> ProgressBar {
    let pb = ProgressBar::new(total_lines);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!("{{spinner:.green}} [{{elapsed_precise}}] [{{bar:40.cyan/blue}}] {{pos}}/{{len}} {} ({{per_sec}}, ETA {{eta}})", entity_type))
            .unwrap()
            .progress_chars("#>-"),
    );
    pb
}
