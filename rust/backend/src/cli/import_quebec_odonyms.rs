use crate::cli::import_common::{
    count_lines, create_progress_bar, format_time, test_database_connection, truncate_tables,
};
use anyhow::{Context, Result};
use colored::Colorize;
use indicatif::ProgressBar;
use serde::de::DeserializeOwned;
use shared::types::quebec_odonyms::{
    DbDesofficializedOdonymRecord, DbOfficialOdonymRecord, DesofficializedOdonymCsvRecord,
    OfficialOdonymCsvRecord,
};
use sqlx::query_builder::Separated;
use sqlx::{Postgres, QueryBuilder, Transaction};
use std::path::Path;
use std::time::Instant;

use crate::db::get_shared_pool;
use crate::db::quebec_odonyms::connection::{
    get_desofficialized_table, get_official_table, get_schema,
};
use crate::mappers::quebec_odonyms_mapper::{csv_desofficialized_to_db, csv_official_to_db};

/// Options for importing Quebec Odonyms data
pub struct ImportQuebecOdonymsOptions {
    pub official_file: String,
    pub desofficialized_file: String,
    pub batch_size: usize,
    pub dry_run: bool,
    pub truncate: bool,
    pub skip_db: bool,
}

/// Main function to import Quebec Odonyms data
pub async fn import_quebec_odonyms(options: ImportQuebecOdonymsOptions) -> Result<()> {
    let official_file_path = &options.official_file;
    let desofficialized_file_path = &options.desofficialized_file;
    let batch_size = options.batch_size;
    let dry_run = options.dry_run;
    let truncate = options.truncate;
    let skip_db = options.skip_db;

    // Get schema and tables from environment
    let schema = get_schema().to_string();
    let official_table = get_official_table().to_string();
    let desofficialized_table = get_desofficialized_table().to_string();

    // Print full table path information
    println!("Using official table: {}.{}", schema, official_table);
    println!(
        "Using desofficialized table: {}.{}",
        schema, desofficialized_table
    );

    // Validate file paths
    let official_path = Path::new(official_file_path);
    let desofficialized_path = Path::new(desofficialized_file_path);

    if !official_path.exists() {
        let err = format!("Official odonyms file not found: {}", official_file_path);
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    if !desofficialized_path.exists() {
        let err = format!(
            "Desofficialized odonyms file not found: {}",
            desofficialized_file_path
        );
        println!("{}", err.red());
        return Err(anyhow::anyhow!(err));
    }

    // The truncation and both files share one transaction: the previous odonyms stay when the import fails
    let mut transaction = if skip_db {
        println!("{}", "SKIP_DB: Skipping all database operations".yellow());
        None
    } else {
        println!("Establishing database connection...");
        let pool = get_shared_pool().await;
        let tables = [official_table.as_str(), desofficialized_table.as_str()];
        test_database_connection(&pool, &schema, &tables).await?;
        if dry_run {
            None
        } else {
            let mut transaction = pool.begin().await.context("Failed to start transaction")?;
            if truncate {
                truncate_tables(&mut *transaction, &schema, &tables).await?;
            }
            Some(transaction)
        }
    };

    // Start timer
    let start_time = Instant::now();

    // Process official odonyms file
    println!(
        "{}",
        format!(
            "Importing official odonyms from {} to table {}.{}",
            official_file_path, schema, official_table
        )
        .blue()
    );

    if dry_run {
        println!(
            "{}",
            "DRY RUN: No data will be inserted into the database".yellow()
        );
    }

    // Get total lines in files (for progress bar)
    let official_total_lines = count_lines(official_file_path)?;
    let official_progress_bar = create_progress_bar(official_total_lines, "Official odonyms");

    let (official_processed, official_inserted) = process_csv_file::<DbOfficialOdonymRecord>(
        official_file_path,
        batch_size,
        Some(official_progress_bar.clone()),
        &official_table,
        &schema,
        transaction.as_mut(),
    )
    .await?;

    // Process desofficialized odonyms file
    println!(
        "{}",
        format!(
            "Importing desofficialized odonyms from {} to table {}.{}",
            desofficialized_file_path, schema, desofficialized_table
        )
        .blue()
    );

    // Get total lines in desofficialized file (for progress bar)
    let desofficialized_total_lines = count_lines(desofficialized_file_path)?;
    let desofficialized_progress_bar =
        create_progress_bar(desofficialized_total_lines, "Desofficialized odonyms");

    let (desofficialized_processed, desofficialized_inserted) =
        process_csv_file::<DbDesofficializedOdonymRecord>(
            desofficialized_file_path,
            batch_size,
            Some(desofficialized_progress_bar.clone()),
            &desofficialized_table,
            &schema,
            transaction.as_mut(),
        )
        .await?;

    if let Some(transaction) = transaction {
        transaction
            .commit()
            .await
            .context("Failed to commit transaction")?;
    }

    // Display summary
    let elapsed_seconds = start_time.elapsed().as_secs_f64();
    let total_processed = official_processed + desofficialized_processed;
    let total_inserted = official_inserted + desofficialized_inserted;
    let records_per_second = total_processed as f64 / elapsed_seconds;

    println!("{}", "\nImport completed successfully!".green());
    println!(
        "Official odonyms: {} processed, {} inserted",
        official_processed.to_string().cyan(),
        official_inserted.to_string().cyan()
    );
    println!(
        "Desofficialized odonyms: {} processed, {} inserted",
        desofficialized_processed.to_string().cyan(),
        desofficialized_inserted.to_string().cyan()
    );
    println!(
        "Total: {} processed, {} inserted",
        total_processed.to_string().cyan(),
        total_inserted.to_string().cyan()
    );
    println!("Time elapsed: {}", format_time(elapsed_seconds).cyan());
    println!(
        "Performance: {} records/second",
        (records_per_second as u64).to_string().cyan()
    );

    // Create a summary file with information about the import
    let summary_file_path = "quebec_odonyms.summary.log".to_string();
    if let Ok(mut file) = std::fs::File::create(&summary_file_path) {
        use std::io::Write;
        writeln!(file, "Import Summary").ok();
        writeln!(file, "==============").ok();
        writeln!(file, "Official CSV file: {}", official_file_path).ok();
        writeln!(
            file,
            "Desofficialized CSV file: {}",
            desofficialized_file_path
        )
        .ok();
        writeln!(file, "Official records processed: {}", official_processed).ok();
        writeln!(file, "Official records inserted: {}", official_inserted).ok();
        writeln!(
            file,
            "Desofficialized records processed: {}",
            desofficialized_processed
        )
        .ok();
        writeln!(
            file,
            "Desofficialized records inserted: {}",
            desofficialized_inserted
        )
        .ok();
        writeln!(file, "Total records processed: {}", total_processed).ok();
        writeln!(file, "Total records inserted: {}", total_inserted).ok();
        writeln!(file, "Time elapsed: {}", format_time(elapsed_seconds)).ok();
        writeln!(file, "Records per second: {:.2}", records_per_second).ok();
        writeln!(file, "Import completed at: {}", chrono::Local::now()).ok();
        println!("Summary written to {}", summary_file_path);
    } else {
        println!("Warning: Could not create summary file");
    }

    Ok(())
}

/// A Quebec odonyms CSV file, read as `Csv` records and inserted as the implementing records
trait OdonymTable: Sized {
    /// CSV record of the file
    type Csv: DeserializeOwned;
    /// Table columns, in the order of the values pushed by [`OdonymTable::bind_values`]
    const COLUMNS: &'static [&'static str];

    /// Database record of a CSV record
    fn from_csv(csv_record: &Self::Csv) -> Self;

    /// Push the values of this record, one per column of [`OdonymTable::COLUMNS`]
    ///
    /// * `row` - Separated builder of the current `VALUES` tuple
    fn bind_values<'args>(&'args self, row: &mut Separated<'_, 'args, Postgres, &'static str>);
}

/// Push a date given as text, empty for none
fn push_date<'args>(row: &mut Separated<'_, 'args, Postgres, &'static str>, date: &'args str) {
    row.push("NULLIF(")
        .push_bind_unseparated(date)
        .push_unseparated(", '')::date");
}

impl OdonymTable for DbOfficialOdonymRecord {
    type Csv = OfficialOdonymCsvRecord;
    const COLUMNS: &'static [&'static str] = &[
        "id",
        "name",
        "mtq_number",
        "entity_type",
        "code_int",
        "municipality",
        "designation",
        "code_int_before_merger",
        "municipality_before_merger",
        "designation_before_merger",
        "decision_date",
        "publication_date",
        "linguistic_origin",
        "specific_part",
        "generic_part",
        "gender",
    ];

    fn from_csv(csv_record: &Self::Csv) -> Self {
        csv_official_to_db(csv_record)
    }

    fn bind_values<'args>(&'args self, row: &mut Separated<'_, 'args, Postgres, &'static str>) {
        row.push_bind(self.id)
            .push_bind(&self.name)
            .push_bind(&self.mtq_number)
            .push_bind(&self.entity_type)
            .push_bind(self.code_int)
            .push_bind(&self.municipality)
            .push_bind(&self.designation)
            .push_bind(self.code_int_before_merger)
            .push_bind(&self.municipality_before_merger)
            .push_bind(&self.designation_before_merger);
        push_date(row, &self.decision_date);
        push_date(row, &self.publication_date);
        row.push_bind(&self.linguistic_origin)
            .push_bind(&self.specific_part)
            .push_bind(&self.generic_part)
            .push_bind(&self.gender);
    }
}

impl OdonymTable for DbDesofficializedOdonymRecord {
    type Csv = DesofficializedOdonymCsvRecord;
    const COLUMNS: &'static [&'static str] = &[
        "original_id",
        "former_official_name",
        "official_name_id",
        "official_name",
        "entity_type",
        "code_int",
        "municipality",
        "designation",
        "code_int_before_merger",
        "municipality_before_merger",
        "designation_before_merger",
        "decision_date",
        "linguistic_origin",
        "specific_part",
        "generic_part",
        "gender",
    ];

    fn from_csv(csv_record: &Self::Csv) -> Self {
        csv_desofficialized_to_db(csv_record)
    }

    fn bind_values<'args>(&'args self, row: &mut Separated<'_, 'args, Postgres, &'static str>) {
        row.push_bind(self.original_id)
            .push_bind(&self.former_official_name)
            .push_bind(self.official_name_id)
            .push_bind(&self.official_name)
            .push_bind(&self.entity_type)
            .push_bind(self.code_int)
            .push_bind(&self.municipality)
            .push_bind(&self.designation)
            .push_bind(self.code_int_before_merger)
            .push_bind(&self.municipality_before_merger)
            .push_bind(&self.designation_before_merger);
        push_date(row, &self.decision_date);
        row.push_bind(&self.linguistic_origin)
            .push_bind(&self.specific_part)
            .push_bind(&self.generic_part)
            .push_bind(&self.gender);
    }
}

/// Import an odonyms CSV file into its table, in batches
///
/// * `file_path` - Path of the CSV file
/// * `batch_size` - Number of records per multi-row insert
/// * `progress_bar` - Progress bar advanced at each record
/// * `table_name` - Target table
/// * `schema` - Schema of the target table
/// * `transaction` - Transaction of the import, left open; the file is only parsed when `None`
///
/// Returns the numbers of processed and inserted records.
async fn process_csv_file<T: OdonymTable>(
    file_path: &str,
    batch_size: usize,
    progress_bar: Option<ProgressBar>,
    table_name: &str,
    schema: &str,
    mut transaction: Option<&mut Transaction<'_, Postgres>>,
) -> Result<(usize, usize)> {
    let start_time = Instant::now();
    let mut total_processed = 0;
    let mut total_inserted = 0;

    let mut reader = csv::ReaderBuilder::new()
        .from_path(file_path)
        .context("Failed to create CSV reader")?;

    let mut records: Vec<T> = Vec::with_capacity(batch_size);
    for result in reader.deserialize::<T::Csv>() {
        let csv_record = result.context("Failed to deserialize CSV record")?;
        records.push(T::from_csv(&csv_record));
        total_processed += 1;
        if let Some(pb) = &progress_bar {
            pb.inc(1);
        }

        if records.len() >= batch_size {
            if let Some(tx) = transaction.as_deref_mut() {
                total_inserted += insert_batch(&records, table_name, schema, tx).await?;
            }
            records.clear();
        }
    }
    if let Some(tx) = transaction {
        total_inserted += insert_batch(&records, table_name, schema, tx).await?;
    }

    if let Some(pb) = progress_bar {
        let elapsed = start_time.elapsed();
        let records_per_sec = if elapsed.as_secs() > 0 {
            total_processed as f64 / elapsed.as_secs_f64()
        } else {
            total_processed as f64
        };
        pb.finish_with_message(format!(
            "Processed {} records in {} ({:.1} records/sec)",
            total_processed,
            format_time(elapsed.as_secs_f64()),
            records_per_sec
        ));
    }

    Ok((total_processed, total_inserted))
}

/// Insert `records` with one multi-row `INSERT`, returning the number of inserted rows
async fn insert_batch<T: OdonymTable>(
    records: &[T],
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }
    let mut query = QueryBuilder::new(format!(
        "INSERT INTO \"{}\".\"{}\" ({}) ",
        schema,
        table_name,
        T::COLUMNS.join(", ")
    ));
    query.push_values(records, |mut row, record| record.bind_values(&mut row));
    let result = query.build().execute(&mut **transaction).await?;
    Ok(result.rows_affected() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_official_csv() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "Identifiant,Toponyme,Numero_MTQ,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Date_parution,Origine_linguistique,Partie_specifique,Partie_generique,Sexe"
        )
        .unwrap();
        writeln!(
            file,
            "12345,Rue Sherbrooke,MTQ-123,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-01,2023-01-15,Français,Sherbrooke,Rue,F"
        )
        .unwrap();
        writeln!(
            file,
            "12346,Boulevard Saint-Laurent,MTQ-124,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-02,2023-01-16,Français,Saint-Laurent,Boulevard,M"
        )
        .unwrap();
        file
    }

    fn create_test_desofficialized_csv() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(
            file,
            "Identifiant,Ancien_nom_officiel,Identifiant_du_nom_officiel,Nom_officiel,Type_entite,Code_geographique,Municipalite,Designation,Code_geographique_avant_fusion,Municipalite_avant_fusion,Designation_avant_fusion,Date_decision,Origine_linguistique,Partie_specifique,Partie_generique,Sexe"
        )
        .unwrap();
        writeln!(
            file,
            "456,Rue Dorchester,12345,Rue Sherbrooke,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-01,Français,Dorchester,Rue,F"
        )
        .unwrap();
        writeln!(
            file,
            "457,Boulevard Saint-Laurent Ouest,12346,Boulevard Saint-Laurent,Voie de communication,66023,Montréal,Ville,65535,Ville-Marie,Arrondissement,2022-12-02,Français,Saint-Laurent Ouest,Boulevard,M"
        )
        .unwrap();
        file
    }

    #[tokio::test]
    async fn test_import_with_dry_run() {
        let official_file = create_test_official_csv();
        let desofficialized_file = create_test_desofficialized_csv();

        let options = ImportQuebecOdonymsOptions {
            official_file: official_file.path().to_str().unwrap().to_string(),
            desofficialized_file: desofficialized_file.path().to_str().unwrap().to_string(),
            batch_size: 100,
            dry_run: true,
            truncate: false,
            skip_db: true, // Skip database operations for this test
        };

        let result = import_quebec_odonyms(options).await;
        assert!(result.is_ok());
    }

    /// Number of bound values and of columns of the insert of the records of a CSV file
    fn bound_and_column_counts<T: OdonymTable>(file: &NamedTempFile) -> (usize, usize) {
        let records: Vec<T> = csv::Reader::from_path(file.path())
            .unwrap()
            .deserialize::<T::Csv>()
            .map(|csv_record| T::from_csv(&csv_record.unwrap()))
            .collect();
        let mut query = QueryBuilder::<Postgres>::new("INSERT INTO t ");
        query.push_values(&records, |mut row, record| record.bind_values(&mut row));
        let bound = query.sql().matches('$').count();
        (bound, records.len() * T::COLUMNS.len())
    }

    #[test]
    fn test_one_value_per_column() {
        let cases = [
            bound_and_column_counts::<DbOfficialOdonymRecord>(&create_test_official_csv()),
            bound_and_column_counts::<DbDesofficializedOdonymRecord>(
                &create_test_desofficialized_csv(),
            ),
        ];
        for (bound, columns) in cases {
            assert!(columns > 0);
            assert_eq!(bound, columns);
        }
    }
}
