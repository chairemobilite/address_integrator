use anyhow::Result;
use shared::types::dgeq::PostalCodeDbRecord;
use sqlx::query_builder::Separated;
use sqlx::Postgres;

use super::table_import::DgeqCsvTable;

/// Postal codes file
impl DgeqCsvTable for PostalCodeDbRecord {
    const PROGRESS_LABEL: &'static str = "Postal codes";
    const PLURAL: &'static str = "postal codes";
    const SINGULAR: &'static str = "postal code";
    const EXPECTED_HEADERS: &'static str =
        "NO_SEQNC_CODE_POSTL;CO_POSTL;NO_SEQNC_MUNCP;NO_SEQNC_POSTL;NO_SEQNC_ODONM;NM_MUNCP;NM_TRI_MUNCP;CO_DESGN_MUNCP;NM_SPECF_ODONM;NM_TRI_ODONM;CO_GENRQ_ODONM;CO_PARTC_LIASN;CO_DIRCT;NM_MUNCP_POSTE_CAND";
    const COLUMNS: &'static [&'static str] = &[
        "no_sequence",
        "postal_code",
        "no_sequence_municipality",
        "no_sequence_postal",
        "no_sequence_odonym",
        "municipality_name",
        "municipality_sortable_name",
        "municipality_code_designation",
        "odonym_name",
        "odonym_sortable_name",
        "odonym_component_code",
        "odonym_code_liaison",
        "odonym_orientation",
        "municipality_name_postal",
    ];

    fn bind_values<'args>(
        &'args self,
        row: &mut Separated<'_, 'args, Postgres, &'static str>,
    ) -> Result<()> {
        row.push_bind(self.no_sequence)
            .push_bind(&self.postal_code)
            .push_bind(self.no_sequence_municipality)
            .push_bind(self.no_sequence_postal)
            .push_bind(self.no_sequence_odonym)
            .push_bind(&self.municipality_name)
            .push_bind(&self.municipality_sortable_name)
            .push_bind(&self.municipality_code_designation)
            .push_bind(&self.odonym_name)
            .push_bind(&self.odonym_sortable_name)
            .push_bind(&self.odonym_component_code)
            .push_bind(&self.odonym_code_liaison)
            .push_bind(&self.odonym_orientation)
            .push_bind(&self.municipality_name_postal);
        Ok(())
    }
}
