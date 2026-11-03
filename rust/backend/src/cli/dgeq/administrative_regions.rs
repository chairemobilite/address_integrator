use anyhow::Result;
use shared::types::dgeq::AdministrativeRegionDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use super::table_import::DgeqCsvTable;

/// Administrative regions file
impl DgeqCsvTable for AdministrativeRegionDbRecord {
    const PROGRESS_LABEL: &'static str = "Administrative regions";
    const PLURAL: &'static str = "administrative regions";
    const SINGULAR: &'static str = "administrative region";
    const EXPECTED_HEADERS: &'static str = "ID_RA;CODE;NOM;NOM_TRI";
    const COLUMNS: &'static [&'static str] = &["id", "code", "name", "sortable_name"];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(self.id)
            .push_bind(&self.code)
            .push_bind(&self.name)
            .push_bind(&self.sortable_name);
        Ok(())
    }
}
