use anyhow::Result;
use shared::types::dgeq::ElementCodeValueDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use crate::cli::dgeq::format_dgeq_date;

use super::table_import::DgeqCsvTable;

/// Element code values file
impl DgeqCsvTable for ElementCodeValueDbRecord {
    const PROGRESS_LABEL: &'static str = "Element code values";
    const PLURAL: &'static str = "element code values";
    const SINGULAR: &'static str = "element code value";
    const EXPECTED_HEADERS: &'static str =
        "NM_ORGAN_ELEMN_CODE;VA_ELEMN_CODE;CO_INDIC_ACTIF;DA_DEBUT_ELEMN;DE_VALR_CODE";
    const COLUMNS: &'static [&'static str] =
        &["shortname", "value", "active", "start_date", "description"];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        // Format the date field using the existing function
        let formatted_start_date =
            format_dgeq_date(&self.start_date).unwrap_or_else(|| self.start_date.clone());

        row.push_bind(&self.shortname)
            .push_bind(&self.value)
            .push_bind(&self.active)
            .push_bind(formatted_start_date)
            .push_unseparated("::date")
            .push_bind(&self.description);
        Ok(())
    }
}
