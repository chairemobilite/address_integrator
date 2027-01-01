//! Units and RQA addresses ignored by hand, in the address validation or from the map editor. An ignored address is a
//! civic number on a street, whatever its source (see `matched_addresses::ignore_address`): the ones of the units and of
//! the RQA are found by their street name.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use super::addresses::{named_addresses, Address, SourceAddress};
use super::tile::unit_addresses_sql;
use crate::db::combined::matched_addresses::IgnoredReasons;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::get_full_addresses_table as get_full_pr_addresses_table;
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Units whose addresses with a civic number are all ignored, with their reasons
///
/// * `ids` - `id_provinc` of the units to search, all of them when None
pub(super) async fn ignored_units(
    ids: Option<&[String]>,
) -> Result<BTreeMap<String, Option<String>>> {
    let ignored = IgnoredReasons::load().await?;
    let (codes, civics) = ignored.codes_and_civics();
    if codes.is_empty() {
        return Ok(BTreeMap::new());
    }
    let pool = get_shared_pool().await;
    // Not `unnest`: the property registry can be on a remote server
    let of_ids = ids.map_or("", |_| "AND id_provinc = ANY($3::text[])");
    let sql = format!(
        "SELECT DISTINCT id_provinc::text FROM {} \
         WHERE code_int = ANY($1::int[]) AND address_civic_number_start = ANY($2::int[]) {of_ids}",
        get_full_pr_addresses_table()
    );
    let mut candidates = sqlx::query_scalar(&sql).bind(codes).bind(civics);
    if let Some(ids) = ids {
        candidates = candidates.bind(ids);
    }
    let candidates: Vec<String> = candidates.fetch_all(&pool).await?;
    if candidates.is_empty() {
        return Ok(BTreeMap::new());
    }
    let addresses: Vec<SourceAddress> =
        sqlx::query_as(&unit_addresses_sql("u.id_provinc = ANY($1::text[])"))
            .bind(candidates)
            .fetch_all(&pool)
            .await?;
    let (named, _) = named_addresses(&addresses, &[]).await?;

    // None for a unit with an address which is not ignored
    let mut reasons: BTreeMap<String, Option<BTreeSet<String>>> = BTreeMap::new();
    for (address, named) in addresses.iter().zip(&named) {
        if address.civics.is_empty() {
            continue;
        }
        let of_unit = reasons
            .entry(address.id.clone())
            .or_insert_with(|| Some(BTreeSet::new()));
        match reason_of(&ignored, address, named) {
            Some(reason) => {
                if let Some(of_unit) = of_unit {
                    of_unit.extend(reason.clone());
                }
            }
            None => *of_unit = None,
        }
    }
    let units = (reasons.into_iter()).filter_map(|(id, reasons)| {
        let text = Vec::from_iter(reasons?).join("; ");
        Some((id, Some(text).filter(|text| !text.is_empty())))
    });
    Ok(units.collect())
}

/// RQA addresses ignored among these ones, with their reason
///
/// * `ids` - Their `identifiant_unique_adresse`
pub(super) async fn ignored_rqa_addresses(
    ids: &[String],
) -> Result<BTreeMap<String, Option<String>>> {
    let ignored = IgnoredReasons::load().await?;
    let (codes, civics) = ignored.codes_and_civics();
    if codes.is_empty() || ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let addresses: Vec<SourceAddress> = sqlx::query_as(&format!(
        "SELECT r.identifiant_unique_adresse::text AS id, r.municipality_code, r.numero_municipal::text AS number, \
         ARRAY[r.numero_municipal::text] AS civics, r.odonyme_recompose_normal::text AS street \
         FROM {} r WHERE r.identifiant_unique_adresse IN (SELECT unnest($1::text[])) \
         AND r.municipality_code IN (SELECT unnest($2::int[])) \
         AND r.numero_municipal IN (SELECT unnest($3::int[])) AND r.odonyme_recompose_normal IS NOT NULL",
        get_full_rqa_table()
    ))
    .bind(ids)
    .bind(codes)
    .bind(civics)
    .fetch_all(&get_shared_pool().await)
    .await?;
    if addresses.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (_, named) = named_addresses(&[], &addresses).await?;
    let reasons = (addresses.iter().zip(&named)).filter_map(|(address, named)| {
        Some((
            address.id.clone(),
            reason_of(&ignored, address, named)?.clone(),
        ))
    });
    Ok(reasons.collect())
}

/// Reason of an address, None when it is not ignored: the one of its first number for a range, as in the address
/// validation
fn reason_of<'a>(
    ignored: &'a IgnoredReasons,
    address: &SourceAddress,
    named: &Address,
) -> Option<&'a Option<String>> {
    let civic = address.civics.first()?;
    let digits = civic.split(|c: char| !c.is_ascii_digit()).next()?;
    let names: Vec<&str> = std::iter::once(address.street.as_str())
        .chain(named.street.as_deref())
        .collect();
    ignored.find(address.municipality_code?, &names, digits.parse().ok()?)
}
