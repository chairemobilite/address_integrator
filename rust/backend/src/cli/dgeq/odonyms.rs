use anyhow::Result;
use shared::types::dgeq::OdonymDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use crate::cli::dgeq::process_date_field;

use super::table_import::DgeqCsvTable;

/// Odonyms file
impl DgeqCsvTable for OdonymDbRecord {
    const PROGRESS_LABEL: &'static str = "Odonyms";
    const PLURAL: &'static str = "odonyms";
    const SINGULAR: &'static str = "odonym";
    const EXPECTED_HEADERS: &'static str =
        "NO_SEQNC_ODONM;NO_SEQNC_MUNCP;NM_SPECF_ODONM;NM_TRI_ODONM;CO_GENRQ_ODONM;DH_MAJ;CO_FORMT_GENRQ;CO_INDIC_OFFCL;CO_TYPE_ODONM;CO_PARTC_LIASN;CO_DIRCT;NO_REFRN_ODONM;RECOMP_INDEX_ODO;RECOMP_NORML_ODO;RECOMP_POSTL_ODO";
    const COLUMNS: &'static [&'static str] = &[
        "no_sequence",
        "no_sequence_municipality",
        "name",
        "sortable_name",
        "component_code",
        "last_update",
        "component_format",
        "is_officialized",
        "type_odonym",
        "code_liaison",
        "orientation",
        "official_no_sequence",
        "full_name_indexing",
        "full_name_normal",
        "full_name_postal_abbreviated",
    ];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        // Empty string for None values, the CASE WHEN in the SQL turns it into NULL
        let official_no_sequence = self
            .official_no_sequence
            .map(|n| n.to_string())
            .unwrap_or_default();
        row.push_bind(self.no_sequence)
            .push_bind(self.no_sequence_municipality)
            .push_bind(&self.name)
            .push_bind(&self.sortable_name)
            .push_bind(&self.component_code)
            .push_bind(process_date_field(&self.last_update))
            .push_unseparated("::date")
            .push_bind(&self.component_format)
            .push_bind(&self.is_officialized)
            .push_bind(&self.type_odonym)
            .push_bind(&self.code_liaison)
            .push_bind(&self.orientation)
            .push("(CASE WHEN ")
            .push_bind_unseparated(official_no_sequence.clone())
            .push_unseparated(" = '' THEN NULL ELSE ")
            .push_bind_unseparated(official_no_sequence)
            .push_unseparated("::integer END)")
            .push_bind(&self.full_name_indexing)
            .push_bind(&self.full_name_normal)
            .push_bind(&self.full_name_postal_abbreviated);
        Ok(())
    }
}
