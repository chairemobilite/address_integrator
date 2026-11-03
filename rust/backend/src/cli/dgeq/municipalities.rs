use anyhow::Result;
use shared::types::dgeq::MunicipalityDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use crate::cli::dgeq::process_date_field;

use super::table_import::DgeqCsvTable;

/// Municipalities file
impl DgeqCsvTable for MunicipalityDbRecord {
    const PROGRESS_LABEL: &'static str = "Municipalities";
    const PLURAL: &'static str = "municipalities";
    const SINGULAR: &'static str = "municipality";
    const EXPECTED_HEADERS: &'static str =
        "NO_SEQNC_MUNCP;NM_MUNCP;NM_TRI_MUNCP;DH_MAJ;CO_MUNCP;CO_DESGN_MUNCP;CO_STAT_MUNCP;CO_REGN_ADMNS;NO_REFRN_MUNCP;LEPMUNRC_ID";
    const COLUMNS: &'static [&'static str] = &[
        "no_sequence",
        "name",
        "sortable_name",
        "last_update",
        "code",
        "code_designation",
        "code_status",
        "code_region_administrative",
        "parent_no_sequence",
        "mrc_id",
    ];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(self.no_sequence)
            .push_bind(&self.name)
            .push_bind(&self.sortable_name)
            .push_bind(process_date_field(&self.last_update))
            .push_unseparated("::date")
            .push_bind(&self.code)
            .push_bind(&self.code_designation)
            .push_bind(&self.code_status)
            .push_bind(&self.code_region_administrative)
            .push_bind(self.parent_no_sequence)
            .push_bind(self.mrc_id);
        Ok(())
    }
}
