use anyhow::{Context, Result};
use chrono::NaiveDate;
use shared::types::dgeq::AddressDbRecord;
use sqlx::query_builder::Separated;
use sqlx::{Pool, Postgres, Transaction};

use super::table_import::{insert_dgeq_batch, process_dgeq_file, DgeqCsvTable};

/// Addresses file
impl DgeqCsvTable for AddressDbRecord {
    const PROGRESS_LABEL: &'static str = "Addresses";
    const PLURAL: &'static str = "addresses";
    const SINGULAR: &'static str = "address";
    const EXPECTED_HEADERS: &'static str = "NO_SEQNC_NO_CIVQ;NO_SEQNC_ODONM;DH_MAJ;CO_POSTL;NO_CIVQ;NO_CIVQ_SUFFX;NO_APPRT;NO_APPRT_SUFFX;CO_CATGR_ADRS;CO_INDIC_ADRS_VALD";
    const COLUMNS: &'static [&'static str] = &[
        "no_sequence",
        "no_sequence_odonym",
        "last_update",
        "postal_code",
        "civic_number",
        "civic_number_suffix",
        "unit_number",
        "unit_number_suffix",
        "address_category",
        "address_validity",
    ];
    const REPLICA_MODE: bool = false;
    const VERIFY_COMMIT_COUNT: bool = false;
    const DRY_RUN_COUNTS_AS_INSERTED: bool = true;

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        // The date might include time component, so extract just the date part
        let date_part = self.last_update.split(' ').next().unwrap_or_default();
        let date = NaiveDate::parse_from_str(date_part, "%Y-%m-%d")
            .with_context(|| format!("Failed to parse date: {}", self.last_update))?;

        row.push_bind(self.no_sequence)
            .push_bind(self.no_sequence_odonym)
            .push_bind(date)
            .push_bind(&self.postal_code)
            .push_bind(&self.civic_number)
            .push_bind(&self.civic_number_suffix)
            .push_bind(&self.unit_number)
            .push_bind(&self.unit_number_suffix)
            .push_bind(&self.address_category)
            .push_bind(&self.address_validity);
        Ok(())
    }
}

/// Process addresses file, see [`process_dgeq_file`]
pub async fn process_addresses_file(
    file_path: &str,
    batch_size: usize,
    dry_run: bool,
    table_name: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
) -> Result<(usize, usize)> {
    process_dgeq_file::<AddressDbRecord>(file_path, batch_size, dry_run, table_name, schema, pool)
        .await
}

/// Insert a batch of addresses, see [`insert_dgeq_batch`]
pub async fn insert_addresses_batch(
    transaction: &mut Transaction<'_, Postgres>,
    records: &[AddressDbRecord],
    schema: &str,
    table_name: &str,
) -> Result<usize> {
    insert_dgeq_batch(records, table_name, schema, transaction).await
}
