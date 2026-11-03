use anyhow::Result;
use shared::types::dgeq::ElementCodeDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use super::table_import::DgeqCsvTable;

/// Element codes file
impl DgeqCsvTable for ElementCodeDbRecord {
    const PROGRESS_LABEL: &'static str = "Element codes";
    const PLURAL: &'static str = "element codes";
    const SINGULAR: &'static str = "element code";
    const EXPECTED_HEADERS: &'static str =
        "NM_ORGAN_ELEMN_CODE;DE_ELEMN_CODE;LG_MAXMM_ELEMN_CODE;LG_MAXMM_DESCR";
    const COLUMNS: &'static [&'static str] = &[
        "shortname",
        "description",
        "max_length",
        "max_length_description",
    ];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(&self.shortname)
            .push_bind(&self.description)
            .push_bind(self.max_length)
            .push_bind(self.max_length_description);
        Ok(())
    }
}
