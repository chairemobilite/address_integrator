//! Addresses of the units and RQA points of a tile as the address validation writes them: with the corrected name of
//! their combined street, and the sources which have them

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::Result;
use serde::Serialize;

use super::civics::{civic_sql, rqa_civic_sql, unit_numbers_columns, unit_street_sql, UnitNumbers};
use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use crate::db::combined::split_streets::{
    rqa_section_join_sql, rqa_section_name_sql, section_name_sql,
};
use crate::db::dgeq::connection::get_full_addresses_table as get_full_dgeq_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_pr_used_units_view,
};
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// Sources of the addresses besides OSM, in the order they are written
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AddressSource {
    /// Property registry
    Pr,
    Rqa,
    Dgeq,
}

/// Address of a unit or of a RQA point
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Address {
    /// Ex: `3095 - 3105 Rue Édouard-Montpetit`, or `407 575 Rue Robert-Élie` for the apartment 407
    pub text: String,
    /// Corrected name of its street, None when it is not a combined street: `text` then has the one of its source
    pub street: Option<String>,
    /// Civic number with its suffix, ex: `12A`, first and last ones of a range, none without number
    pub civics: Vec<String>,
    /// Its own source, and the others with all these numbers on this street of the municipality, none when it is not a
    /// combined street. OSM is left out: the one of an editor is more recent than the database.
    pub sources: Vec<AddressSource>,
}

/// Address with the street name of its source
#[derive(Debug, sqlx::FromRow)]
pub(super) struct SourceAddress {
    /// `id_provinc` or `identifiant_unique_adresse`
    pub id: String,
    pub municipality_code: Option<i32>,
    /// What is before the street name, empty without number
    pub number: String,
    /// See `Address::civics`
    pub civics: Vec<String>,
    pub street: String,
}

impl SourceAddress {
    fn text(&self, street: &str) -> String {
        format!("{} {street}", self.number).trim_start().to_string()
    }
}

#[derive(sqlx::FromRow)]
struct CombinedStreet {
    id: i32,
    corrected: String,
    pr_name: Option<String>,
    rqa_name: Option<String>,
}

/// Combined streets of the addresses of a municipality in a tile, with the civic numbers the sources have there
struct Streets {
    by_id: HashMap<i32, CombinedStreet>,
    /// Streets of the property registry and RQA addresses known by more than their name, by id and street name of the
    /// address: the streets in sections share their names
    links: HashMap<(String, String), i32>,
    /// Civic numbers of the RQA and of the DGEQ by street id
    civics: HashSet<(AddressSource, i32, String)>,
    unit_numbers: HashMap<i32, Vec<UnitNumbers>>,
}

impl Streets {
    /// Streets with the name of an address, only its own one when it is linked to it
    fn of(&self, address: &SourceAddress, source: AddressSource) -> Vec<&CombinedStreet> {
        let link = (self.links).get(&(address.id.clone(), address.street.clone()));
        if let Some(street) = link.and_then(|id| self.by_id.get(id)) {
            return vec![street];
        }
        let name_of = |street: &CombinedStreet| match source {
            AddressSource::Pr => street.pr_name.clone(),
            _ => street.rqa_name.clone(),
        };
        (self.by_id.values())
            .filter(|street| name_of(street).as_ref() == Some(&address.street))
            .collect()
    }

    fn has(&self, source: AddressSource, street: &CombinedStreet, civic: &str) -> bool {
        match source {
            AddressSource::Pr => (self.unit_numbers.get(&street.id))
                .is_some_and(|addresses| addresses.iter().any(|numbers| numbers.has(civic))),
            _ => (self.civics).contains(&(source, street.id, civic.to_string())),
        }
    }

    fn named(&self, address: &SourceAddress, own_source: AddressSource) -> Address {
        let streets = self.of(address, own_source);
        let names: BTreeSet<&str> = streets.iter().map(|s| s.corrected.as_str()).collect();
        let street = match Vec::from_iter(names).as_slice() {
            [] => None,
            [name] => Some(name.to_string()),
            // Sections of a street: without the discriminator, in parentheses, the one of the address being unknown
            [name, ..] => name.split(" (").next().map(str::to_string),
        };
        let has_all = |source| {
            !address.civics.is_empty()
                && (address.civics.iter())
                    .all(|civic| streets.iter().any(|street| self.has(source, street, civic)))
        };
        let sources = [AddressSource::Pr, AddressSource::Rqa, AddressSource::Dgeq]
            .into_iter()
            .filter(|&source| street.is_some() && (source == own_source || has_all(source)))
            .collect();
        Address {
            text: address.text(street.as_ref().unwrap_or(&address.street)),
            street,
            civics: address.civics.clone(),
            sources,
        }
    }
}

/// Combined streets of units and of RQA addresses, by municipality
async fn streets_by_municipality(
    units: &[SourceAddress],
    rqa: &[SourceAddress],
) -> Result<HashMap<Option<i32>, Streets>> {
    let codes: HashSet<i32> = (units.iter().chain(rqa))
        .filter_map(|address| address.municipality_code)
        .collect();
    let mut streets = HashMap::new();
    for code in codes {
        let is_there = |address: &&SourceAddress| address.municipality_code == Some(code);
        let units = Vec::from_iter(units.iter().filter(is_there));
        let rqa = Vec::from_iter(rqa.iter().filter(is_there));
        streets.insert(Some(code), streets_of(code, &units, &rqa).await?);
    }
    Ok(streets)
}

/// Ids of the combined streets of units and of RQA addresses
pub(super) async fn combined_street_ids(
    units: &[SourceAddress],
    rqa: &[SourceAddress],
) -> Result<Vec<i32>> {
    let streets = streets_by_municipality(units, rqa).await?;
    let units = units.iter().map(|address| (address, AddressSource::Pr));
    let rqa = rqa.iter().map(|address| (address, AddressSource::Rqa));
    let ids: BTreeSet<i32> = (units.chain(rqa))
        .filter_map(|(address, source)| {
            Some(streets.get(&address.municipality_code)?.of(address, source))
        })
        .flatten()
        .map(|street| street.id)
        .collect();
    Ok(Vec::from_iter(ids))
}

/// Addresses of units and of RQA points with the names of their combined streets and their sources, in the same order
pub(super) async fn named_addresses(
    units: &[SourceAddress],
    rqa: &[SourceAddress],
) -> Result<(Vec<Address>, Vec<Address>)> {
    let streets = streets_by_municipality(units, rqa).await?;
    let named = |addresses: &[SourceAddress], source| {
        (addresses.iter())
            .map(|address| match streets.get(&address.municipality_code) {
                Some(streets) => streets.named(address, source),
                None => Address {
                    text: address.text(&address.street),
                    street: None,
                    civics: address.civics.clone(),
                    sources: vec![],
                },
            })
            .collect()
    };
    Ok((
        named(units, AddressSource::Pr),
        named(rqa, AddressSource::Rqa),
    ))
}

/// Combined streets of the addresses of the municipality `code`: `units` and `rqa` are all its addresses to name
async fn streets_of(
    code: i32,
    units: &[&SourceAddress],
    rqa: &[&SourceAddress],
) -> Result<Streets> {
    let (unit_links, rqa_links) =
        tokio::try_join!(linked_streets(code, units), rqa_sections(code, rqa))?;
    let links: HashMap<(String, String), i32> = (unit_links.into_iter().chain(rqa_links))
        .map(|(id, name, street)| ((id, name), street))
        .collect();
    let names = |addresses: &[&SourceAddress]| {
        let names: HashSet<String> = addresses.iter().map(|a| a.street.clone()).collect();
        Vec::from_iter(names)
    };
    let streets: Vec<CombinedStreet> = sqlx::query_as(&format!(
        "SELECT id, corrected, pr_name, rqa_name FROM {} \
         WHERE municipality_code = $1 AND corrected IS NOT NULL \
         AND (pr_name IN (SELECT unnest($2::text[])) OR rqa_name IN (SELECT unnest($3::text[])) \
             OR id IN (SELECT unnest($4::int[])))",
        get_full_combined_streets_table()
    ))
    .bind(code)
    .bind(names(units))
    .bind(names(rqa))
    .bind(Vec::from_iter(links.values().copied()))
    .fetch_all(&get_shared_pool().await)
    .await?;
    let ids = Vec::from_iter(streets.iter().map(|street| street.id));
    let (rqa_civics, dgeq_civics, numbers) = tokio::try_join!(
        rqa_civics(code, &ids),
        dgeq_civics(&ids),
        unit_numbers(code, &ids, rqa)
    )?;
    let with_source = |civics: Vec<(i32, String)>, source| {
        (civics.into_iter()).map(move |(street, civic)| (source, street, civic))
    };
    let mut numbers_by_street: HashMap<i32, Vec<UnitNumbers>> = HashMap::new();
    for StreetNumbers { street_id, numbers } in numbers {
        numbers_by_street
            .entry(street_id)
            .or_default()
            .push(numbers);
    }
    Ok(Streets {
        by_id: (streets.into_iter())
            .map(|street| (street.id, street))
            .collect(),
        links,
        civics: with_source(rqa_civics, AddressSource::Rqa)
            .chain(with_source(dgeq_civics, AddressSource::Dgeq))
            .collect(),
        unit_numbers: numbers_by_street,
    })
}

/// Combined streets linked to property registry addresses, with the id and the street name of the address
async fn linked_streets(code: i32, units: &[&SourceAddress]) -> Result<Vec<(String, String, i32)>> {
    let ids: Vec<&String> = units.iter().map(|address| &address.id).collect();
    let links = sqlx::query_as(&format!(
        "SELECT l.source_id::text, l.source_street_name::text, c.id FROM {} l \
         JOIN {} c ON c.id = l.combined_street_id \
         WHERE l.source = 'pr' AND l.source_id IN (SELECT unnest($2::text[])) AND c.municipality_code = $1",
        get_full_combined_street_source_links_table(),
        get_full_combined_streets_table()
    ))
    .bind(code)
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(links)
}

/// SQL of the RQA addresses `r` of the municipality $1 with their combined street `c`, or the one of their section
fn rqa_streets_sql() -> String {
    format!(
        "{} r {} JOIN {} c ON c.municipality_code = r.municipality_code \
             AND c.rqa_name = r.odonyme_recompose_normal AND {} = {} \
         WHERE r.municipality_code = $1",
        get_full_rqa_table(),
        rqa_section_join_sql("r", "$1"),
        get_full_combined_streets_table(),
        section_name_sql("c", "rqa_name"),
        rqa_section_name_sql("r"),
    )
}

/// Combined streets of RQA addresses, with the id and the street name of the address
async fn rqa_sections(code: i32, rqa: &[&SourceAddress]) -> Result<Vec<(String, String, i32)>> {
    let ids: Vec<&String> = rqa.iter().map(|address| &address.id).collect();
    let sections = sqlx::query_as(&format!(
        "SELECT r.identifiant_unique_adresse::text, c.rqa_name::text, c.id FROM {} \
         AND r.identifiant_unique_adresse IN (SELECT unnest($2::text[]))",
        rqa_streets_sql()
    ))
    .bind(code)
    .bind(ids)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(sections)
}

/// Civic numbers of the current RQA addresses of combined streets, with the id of the street
async fn rqa_civics(code: i32, streets: &[i32]) -> Result<Vec<(i32, String)>> {
    let civics = sqlx::query_as(&format!(
        "SELECT DISTINCT c.id, {} FROM {} AND c.id IN (SELECT unnest($2::int[])) \
         AND r.numero_municipal IS NOT NULL AND NOT {}",
        rqa_civic_sql("r"),
        rqa_streets_sql(),
        is_ended_sql("r.date_fin")
    ))
    .bind(code)
    .bind(streets)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(civics)
}

/// Civic numbers of the DGEQ addresses of combined streets, with the id of the street
async fn dgeq_civics(streets: &[i32]) -> Result<Vec<(i32, String)>> {
    let civics = sqlx::query_as(&format!(
        "SELECT DISTINCT c.id, {} FROM {} c JOIN {} d ON d.no_sequence_odonym = c.dgeq_odonym_no_sequence \
         WHERE c.id IN (SELECT unnest($1::int[])) AND d.civic_number IS NOT NULL",
        civic_sql("d.civic_number", "d.civic_number_suffix"),
        get_full_combined_streets_table(),
        get_full_dgeq_table()
    ))
    .bind(streets)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(civics)
}

/// Numbers of a property registry address on a combined street
#[derive(sqlx::FromRow)]
struct StreetNumbers {
    street_id: i32,
    #[sqlx(flatten)]
    numbers: UnitNumbers,
}

/// Property registry addresses of combined streets which can have the civic numbers of `rqa`: those starting with one of
/// these numbers, and the ranges
async fn unit_numbers(
    code: i32,
    streets: &[i32],
    rqa: &[&SourceAddress],
) -> Result<Vec<StreetNumbers>> {
    let numbers: HashSet<i32> = (rqa.iter().flat_map(|address| &address.civics))
        .filter_map(|civic| {
            civic
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        })
        .collect();
    let (street, street_joins) = unit_street_sql("a");
    // The numbers are filtered first: writing the street name of all the addresses of a city is slow
    let numbers = sqlx::query_as(&format!(
        "SELECT DISTINCT c.id AS street_id, {} \
         FROM {} a JOIN {} u ON u.id_provinc = a.id_provinc {street_joins} \
         JOIN {} c ON c.municipality_code = a.code_int AND c.pr_name = {street} \
         LEFT JOIN {} l ON l.source = 'pr' AND l.source_id = a.id_provinc AND l.source_street_name = c.pr_name \
         WHERE a.code_int = $1 AND a.address_civic_number_start > 0 \
         AND (a.address_civic_number_start IN (SELECT unnest($3::int[])) \
             OR a.address_civic_number_end > a.address_civic_number_start) \
         AND c.id IN (SELECT unnest($2::int[])) AND COALESCE(l.combined_street_id, c.id) = c.id",
        unit_numbers_columns("a"),
        get_full_pr_addresses_table(),
        get_full_pr_used_units_view(),
        get_full_combined_streets_table(),
        get_full_combined_street_source_links_table()
    ))
    .bind(code)
    .bind(streets)
    .bind(Vec::from_iter(numbers))
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(numbers)
}
