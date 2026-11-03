use anyhow::Result;
use shared::types::dgeq::OdonymComponentDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use super::table_import::DgeqCsvTable;

/// Odonym components file
impl DgeqCsvTable for OdonymComponentDbRecord {
    const PROGRESS_LABEL: &'static str = "Odonym components";
    const PLURAL: &'static str = "odonym components";
    const SINGULAR: &'static str = "odonym component";
    const EXPECTED_HEADERS: &'static str =
        "CO_GENRQ_ODONM;CO_FORMT_GENRQ;NM_GENRQ;CO_INDIC_IMPRS_ODONM;DE_COMPS_DESGN;DE_COMPS_DE;DE_COMPS_A;CO_INDIC_VOIE;NM_ABRVT_POSTL;CO_LANG";
    const COLUMNS: &'static [&'static str] = &[
        "code_generique",
        "format",
        "name",
        "position",
        "prefix_alone",
        "prefix_first",
        "prefix_second",
        "is_street",
        "postal_name",
        "language",
    ];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(&self.code)
            .push_bind(&self.format)
            .push_bind(&self.name)
            .push_bind(&self.position)
            .push_bind(&self.prefix_alone)
            .push_bind(&self.prefix_first)
            .push_bind(&self.prefix_second)
            .push_bind(&self.is_street)
            .push_bind(&self.postal_name)
            .push_bind(&self.language);
        Ok(())
    }
}
