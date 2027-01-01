//! What the RQA and the DGEQ know of the addresses of a door, for its panel in the map editor

use anyhow::Result;
use serde::Serialize;

use super::addresses::{combined_street_ids, SourceAddress};
use super::civics::{civic_sql, rqa_civic_sql};
use super::tile::unit_addresses_sql;
use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::dgeq::connection::{
    get_full_addresses_table as get_full_dgeq_table, get_full_element_code_values_table,
};
use crate::db::get_shared_pool;
use crate::db::rqa::address_history::{get_changes_of_addresses, AddressChange};
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Address of the RQA, with the values of its columns as they are: None when they are empty
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RqaAddressDetails {
    /// `identifiant_unique_adresse`
    pub id: String,
    /// Civic number with its suffix, ex: `12A`
    pub civic: Option<String>,
    pub street: Option<String>,
    /// Ex: `Étalement Vertical`
    pub unit_type: Option<String>,
    pub unit_number: Option<String>,
    pub postal_code: Option<String>,
    pub municipality: Option<String>,
    pub borough: Option<String>,
    /// `etat`, ex: `Certifiée`
    pub state: Option<String>,
    /// Ex: `RESI`
    pub category: Option<String>,
    pub use_code: Option<String>,
    /// Number of units of the building
    pub unit_count: Option<i32>,
    /// `qualite_positionnement_geometrique`, ex: `Géocodée`
    pub positioning: Option<String>,
    /// `caracteristique_adresse`, ex: `Isolée`
    pub characteristic: Option<String>,
    /// Numbers of its lots, ex: `1234567`
    pub lots: Option<String>,
    /// `matricule_unite_evaluation`
    pub assessment_id: Option<String>,
    /// Ex: `2026-01-31`
    pub created_on: Option<String>,
    pub modified_on: Option<String>,
}

/// Address of the DGEQ
#[derive(Debug, PartialEq, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DgeqAddressDetails {
    /// `no_sequence`
    pub id: i32,
    /// Civic number with its suffix, ex: `12A`
    pub civic: String,
    pub unit_number: Option<String>,
    pub postal_code: Option<String>,
    /// Code of its category, ex: `C`, None for most of the addresses
    pub category: Option<String>,
    /// Ex: `Commerciale`
    pub category_description: Option<String>,
    /// Ex: `2026-01-31`
    pub modified_on: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct AddressDetails {
    pub rqa: Vec<RqaAddressDetails>,
    /// What changed in the RQA addresses, by version
    pub rqa_changes: Vec<AddressChange>,
    pub dgeq: Vec<DgeqAddressDetails>,
}

/// Details of the addresses of a door, by civic number and unit
///
/// * `unit_ids` - Property registry units of the door (`id_provinc`)
/// * `rqa_ids` - Its RQA addresses (`identifiant_unique_adresse`)
/// * `civics` - Its civic numbers with their suffix, ex: `12A`: its DGEQ addresses have them, on the combined streets of
///   the units and of the RQA addresses
pub async fn address_details(
    unit_ids: &[String],
    rqa_ids: &[String],
    civics: &[String],
) -> Result<AddressDetails> {
    let pool = get_shared_pool().await;
    let (rqa, rqa_changes, dgeq) = tokio::try_join!(
        rqa_details(rqa_ids),
        get_changes_of_addresses(rqa_ids, &pool),
        dgeq_details(unit_ids, rqa_ids, civics)
    )?;
    Ok(AddressDetails {
        rqa,
        rqa_changes,
        dgeq,
    })
}

/// SQL of a text column, null when it is empty
fn text_sql(column: &str) -> String {
    format!("NULLIF(trim({column}), '')")
}

/// SQL of the unit number of an address, null without one
fn unit_number_sql(number: &str, suffix: &str) -> String {
    text_sql(&format!("concat({number}, {suffix})"))
}

async fn rqa_details(ids: &[String]) -> Result<Vec<RqaAddressDetails>> {
    let text = |column: &str| text_sql(&format!("r.{column}"));
    let details = sqlx::query_as(&format!(
        "SELECT r.identifiant_unique_adresse::text AS id, {} AS civic, {} AS street, {} AS unit_type, \
         {} AS unit_number, {} AS postal_code, {} AS municipality, {} AS borough, {} AS state, {} AS category, \
         {} AS use_code, r.nombre_unite AS unit_count, {} AS positioning, {} AS characteristic, {} AS lots, \
         {} AS assessment_id, r.date_creation::date::text AS created_on, r.date_modification::date::text AS modified_on \
         FROM {} r WHERE r.identifiant_unique_adresse IN (SELECT unnest($1::text[])) \
         ORDER BY r.numero_municipal, r.numero_municipal_suffixe, length(r.numero_unite), r.numero_unite, r.id",
        rqa_civic_sql("r"),
        text("odonyme_recompose_normal"),
        text("type_unite"),
        text("numero_unite"),
        text("code_postal"),
        text("nom_municipalite"),
        text("nom_arrondissement"),
        text("etat"),
        text("categorie"),
        text("code_utilisation"),
        text("qualite_positionnement_geometrique"),
        text("caracteristique_adresse"),
        text("numero_lot"),
        text("matricule_unite_evaluation"),
        get_full_rqa_table()
    ))
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(details)
}

async fn dgeq_details(
    unit_ids: &[String],
    rqa_ids: &[String],
    civics: &[String],
) -> Result<Vec<DgeqAddressDetails>> {
    let pool = get_shared_pool().await;
    // Not `unnest`: the property registry can be on a remote server
    let units: Vec<SourceAddress> =
        sqlx::query_as(&unit_addresses_sql("u.id_provinc = ANY($1::text[])"))
            .bind(unit_ids)
            .fetch_all(&pool)
            .await?;
    let rqa: Vec<SourceAddress> = sqlx::query_as(&format!(
        "SELECT r.identifiant_unique_adresse::text AS id, r.municipality_code, '' AS number, \
         ARRAY[]::text[] AS civics, r.odonyme_recompose_normal::text AS street \
         FROM {} r WHERE r.identifiant_unique_adresse IN (SELECT unnest($1::text[])) \
         AND r.odonyme_recompose_normal IS NOT NULL",
        get_full_rqa_table()
    ))
    .bind(rqa_ids)
    .fetch_all(&pool)
    .await?;
    let streets = combined_street_ids(&units, &rqa).await?;
    let civic = civic_sql("d.civic_number", "d.civic_number_suffix");
    let details = sqlx::query_as(&format!(
        "SELECT d.no_sequence AS id, {civic} AS civic, {} AS unit_number, {} AS postal_code, {} AS category, \
         v.description::text AS category_description, d.last_update::text AS modified_on \
         FROM {} d LEFT JOIN {} v ON v.shortname = 'CO_CATGR_ADRS' AND v.value = d.address_category \
         WHERE d.no_sequence_odonym IN (SELECT dgeq_odonym_no_sequence FROM {} WHERE id IN (SELECT unnest($1::int[]))) \
         AND {civic} IN (SELECT unnest($2::text[])) \
         ORDER BY civic, length(d.unit_number), d.unit_number, d.no_sequence",
        unit_number_sql("d.unit_number", "d.unit_number_suffix"),
        text_sql("d.postal_code"),
        text_sql("d.address_category"),
        get_full_dgeq_table(),
        get_full_element_code_values_table(),
        get_full_combined_streets_table()
    ))
    .bind(streets)
    .bind(civics)
    .fetch_all(&pool)
    .await?;
    Ok(details)
}
