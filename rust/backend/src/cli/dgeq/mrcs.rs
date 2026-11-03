use anyhow::Result;
use shared::types::dgeq::MrcDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use super::table_import::DgeqCsvTable;

/// MRCs file
impl DgeqCsvTable for MrcDbRecord {
    const PROGRESS_LABEL: &'static str = "MRCs";
    const PLURAL: &'static str = "MRCs";
    const SINGULAR: &'static str = "MRC";
    const EXPECTED_HEADERS: &'static str = "ID_MRC;NOM;NOM_TRI;CODE;CODE_CATEGORIE";
    const COLUMNS: &'static [&'static str] = &["id", "name", "sortable_name", "code", "category"];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(self.id)
            .push_bind(&self.name)
            .push_bind(&self.sortable_name)
            .push_bind(self.code)
            .push_bind(&self.category);
        Ok(())
    }
}
