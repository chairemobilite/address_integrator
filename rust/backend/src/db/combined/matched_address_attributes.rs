//! Attributes of each source of a matched address (see `matched_addresses`), shown in the address validation.

use std::collections::HashSet;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::types::address_validation::MATRICULE_LENGTH;
use shared::types::parsed_street::ParsedStreet;
use shared::utils::format_postal_code_with_space;
use sqlx::Row;

use crate::db::combined::connection::get_full_combined_address_decisions_table;
use crate::db::combined::connection::{
    get_full_combined_streets_table, get_full_dgeq_addresses_view,
};
use crate::db::combined::decision_versions::revalidate_sql;
use crate::db::combined::matched_addresses::{
    combined_names, osm_street_name_sql, postal_city_names,
};
use crate::db::combined::split_streets::{
    rqa_section_join_sql, rqa_section_name_sql, section_name_sql,
};
use crate::db::dgeq::connection::get_full_addresses_table as get_full_dgeq_addresses_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use crate::db::rqa::address_history::{is_removed_sql, next_version_sql, previous_version_sql};
use crate::db::rqa::connection::{
    get_full_address_history_table, get_full_addresses_table as get_full_rqa_table,
};
use crate::db::rqa::corrected_units::{invalid_suffix_sql, shown_suffix_sql, unit_sql};
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::utils::street_names::{discriminator, parse_street};

/// Matched address, from the properties of its map point
#[derive(Debug, Deserialize)]
pub struct MatchedAddress {
    /// Property registry unit, none for a RQA address without property registry address
    pub id_provinc: Option<String>,
    /// Other property registry units with the same address, combined with it
    pub id_provinc_meme_adresse: Option<Vec<String>>,
    /// Municipality code
    pub code: i32,
    pub numero: i32,
    /// RQA street name, with its discriminator, of a combined address, else the property registry one
    pub odonyme: String,
    pub combinee: bool,
    /// RQA street name with this civic number on the street of an address not combined
    pub odonyme_rqa: Option<String>,
    /// RQA name of the street of an address not combined whose civic number is not in the RQA on it, e.g. its
    /// section
    pub odonyme_section: Option<String>,
    /// OSM id of the OSM address of a combined address
    pub osm_id: Option<String>,
}

/// Database row of a source of a matched address
#[derive(Debug, Serialize)]
pub struct SourceRow {
    /// `combined` (street), `pr`, `pr_address`, `rqa`, `rqa_removed`, `dgeq` or `osm`
    pub source: &'static str,
    /// `[column, value]` pairs in the table column order, without the geometries
    pub attributes: Value,
    /// `[longitude, latitude]` of the property registry unit, of the RQA address and of the OSM address
    pub coordinates: Option<[f64; 2]>,
}

/// Combined street name and rows of the sources of a matched address
#[derive(Debug, Serialize)]
pub struct MatchedAddressSources {
    /// Corrected (homogenized) name of the combined street, parsed into its components
    pub street: Option<ParsedStreet>,
    pub rows: Vec<SourceRow>,
}

/// Columns of the point of the rows with a `geog`
const POINT_COLUMNS: &str = ", ST_X(t.geog::geometry) AS lon, ST_Y(t.geog::geometry) AS lat";
/// Columns of the point of the rows without geometry
const NO_POINT_COLUMNS: &str = ", NULL::float8 AS lon, NULL::float8 AS lat";

/// Query of the attributes (see `SourceRow`) of the distinct rows `t` of `from`, followed by `columns`
/// (`lon` and `lat` at least)
fn rows_sql(from: &str, columns: &str) -> String {
    format!(
        "SELECT DISTINCT (SELECT json_agg(json_build_array(key, value) ORDER BY position) \
         FROM json_each(row_to_json(t)) WITH ORDINALITY AS attribute(key, value, position) \
         WHERE key NOT IN ('geog', 'geom'))::text AS attributes{columns} FROM {from}"
    )
}

/// Combined street of the RQA street name (corrected, i.e. homogenized, and normalized names), rows of the
/// property registry units (`id_provinc` and those with the same address, `id_provinc_meme_adresse`), of their
/// addresses with the civic number (or a civic number range containing it), and of the RQA and DGEQ
/// addresses with the civic number on the street (the DGEQ on the name without discriminator), with the
/// parsed name of the combined street, and the rows of the OSM addresses with the civic number on the street and of
/// its matched OSM address (`osm_id`). The RQA street name is `odonyme`
/// for a combined address, else `odonyme_rqa`. A RQA address whose matricule is the one of another property
/// registry unit with an address at the civic number is the address of this other unit (see
/// `matched_addresses::Unmatched::RqaOfOtherUnit`): it is left out. A RQA address without property registry
/// address has the rows of the property registry unit of its matricule and of its addresses with the civic number,
/// if any, without the point of the unit: a unit which is not used (see `pr_used_units`), e.g. a vacant lot, shown
/// with its attributes only. An address without current RQA address has the rows of the addresses removed from the RQA
/// with the civic number on the street (`rqa_removed`, see `address_history`): the RQA had it.
pub async fn get_matched_address_attributes(
    address: &MatchedAddress,
) -> Result<MatchedAddressSources> {
    let pool = get_shared_pool().await;
    let rqa_name = if address.combinee {
        Some(&address.odonyme)
    } else {
        address
            .odonyme_rqa
            .as_ref()
            .or(address.odonyme_section.as_ref())
    };
    let code = address.code;
    // Matricules of the current RQA addresses with the civic number on the street
    let rqa_matricules = format!(
        "SELECT r.matricule_unite_evaluation FROM {table} r {section} WHERE {name} = $4 \
         AND r.municipality_code = $3 AND r.numero_municipal = $2 AND NOT {ended}",
        table = get_full_rqa_table(),
        ended = is_ended_sql("r.date_fin"),
        section = rqa_section_join_sql("r", "$3"),
        name = rqa_section_name_sql("r"),
    );
    // Without property registry unit, the units of the matricules of the RQA addresses, without their point
    let is_rqa_unit = format!(
        "$1::text[] IS NULL AND code_int = $3 AND right(id_provinc, {MATRICULE_LENGTH}) IN ({rqa_matricules})"
    );
    let queries = [
        (
            "combined",
            rows_sql(
                &format!(
                    "(SELECT id, corrected, normalized, rqrr_name FROM {} c \
                     WHERE municipality_code = $3 AND {name} = $4) t",
                    get_full_combined_streets_table(),
                    name = section_name_sql("c", "rqa_name")
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "pr",
            rows_sql(
                &format!(
                    "{} t WHERE id_provinc = ANY($1)",
                    get_full_property_registry_table()
                ),
                POINT_COLUMNS,
            ),
        ),
        (
            "pr_address",
            rows_sql(
                &format!(
                    "{} t WHERE id_provinc = ANY($1) AND $2 BETWEEN address_civic_number_start \
                     AND GREATEST(address_civic_number_start, address_civic_number_end)",
                    get_full_pr_addresses_table()
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "pr",
            rows_sql(
                &format!(
                    "{} t WHERE {is_rqa_unit}",
                    get_full_property_registry_table()
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "pr_address",
            rows_sql(
                &format!(
                    "{} t WHERE {is_rqa_unit} AND $2 BETWEEN address_civic_number_start \
                     AND GREATEST(address_civic_number_start, address_civic_number_end)",
                    get_full_pr_addresses_table()
                ),
                NO_POINT_COLUMNS,
            ),
        ),
        (
            "rqa",
            rows_sql(
                &format!(
                    "(SELECT r.*, {unit} AS unite_corrigee, {suffix} AS suffixe_corrige, \
                     COALESCE({invalid}, false) AS suffixe_invalide, \
                     CASE WHEN {revalidate} THEN NULL ELSE d.action::text END AS decision, \
                     {revalidate} AS a_revalider, \
                     COALESCE(d.report, false) AS signalee, d.reason AS raison_decision, \
                     d.report_reason AS raison_signalement, \
                     h.first_version AS premiere_version, {previous_version} AS version_precedente \
                     FROM {table} r LEFT JOIN {history} h USING (identifiant_unique_adresse) \
                     LEFT JOIN {decisions} d ON d.source = 'rqa' AND d.source_id = r.identifiant_unique_adresse \
                     {section} WHERE {name} = $4) t \
                     WHERE municipality_code = $3 AND numero_municipal = $2 AND NOT {ended} \
                     AND NOT EXISTS (SELECT 1 FROM {pr_addresses} o WHERE o.code_int = $3 \
                         AND o.id_provinc <> ALL($1) \
                         AND right(o.id_provinc, {MATRICULE_LENGTH}) = t.matricule_unite_evaluation \
                         AND $2 BETWEEN o.address_civic_number_start \
                             AND GREATEST(o.address_civic_number_start, o.address_civic_number_end))",
                    pr_addresses = get_full_pr_addresses_table(),
                    section = rqa_section_join_sql("r", "$3"),
                    name = rqa_section_name_sql("r"),
                    unit = unit_sql("r"),
                    suffix = shown_suffix_sql("r"),
                    invalid = invalid_suffix_sql("r"),
                    ended = is_ended_sql("date_fin"),
                    table = get_full_rqa_table(),
                    decisions = get_full_combined_address_decisions_table(),
                    revalidate = revalidate_sql("d"),
                    previous_version = previous_version_sql("h"),
                    history = get_full_address_history_table(),
                ),
                POINT_COLUMNS,
            ),
        ),
        (
            "dgeq",
            rows_sql(
                // The date of the last update of the address by the DGEQ is not in the view
                &format!(
                    "(SELECT v.*, a.last_update FROM {} v JOIN {} a ON a.no_sequence = v.no_sequence) t \
                     WHERE municipality_code = $3 AND civic_number = $2",
                    get_full_dgeq_addresses_view(),
                    get_full_dgeq_addresses_table()
                ),
                &format!("{NO_POINT_COLUMNS}, t.dgeq_odonym_street_name AS street_name"),
            ),
        ),
    ];
    let unit_ids: Option<Vec<&String>> = address.id_provinc.as_ref().map(|id| {
        std::iter::once(id)
            .chain(address.id_provinc_meme_adresse.iter().flatten())
            .collect()
    });
    let name = rqa_name.unwrap_or(&address.odonyme);
    let base = name.split(" (").next().unwrap_or(name);
    let key = street_key(base, code);
    let mut rows = Vec::new();
    for (source, query) in queries {
        for row in sqlx::query(&query)
            .bind(&unit_ids)
            .bind(address.numero)
            .bind(code)
            .bind(rqa_name)
            .fetch_all(&pool)
            .await?
        {
            if source == "dgeq" {
                let name: Option<String> = row.get("street_name");
                if name.is_none_or(|name| street_key(&name, code) != key) {
                    continue;
                }
            }
            let attributes: Option<String> = row.get("attributes");
            let (lon, lat): (Option<f64>, Option<f64>) = (row.get("lon"), row.get("lat"));
            rows.push(SourceRow {
                source,
                attributes: serde_json::from_str(attributes.as_deref().unwrap_or("[]"))?,
                coordinates: lon.zip(lat).map(|(lon, lat)| [lon, lat]),
            });
        }
    }
    // The RQA street name is compared as is: the history does not tell the section of a street in sections
    let removed = rows_sql(
        &format!(
            "(SELECT h.*, {next_version} AS version_suivante FROM {history} h WHERE h.municipality_code = $1 \
             AND h.odonyme_recompose_normal = $2 AND h.numero_municipal = $3 AND {removed} \
             AND NOT EXISTS (SELECT 1 FROM {rqa} r WHERE r.municipality_code = $1 \
                 AND r.odonyme_recompose_normal = $2 AND r.numero_municipal = $3 AND NOT {ended})) t",
            next_version = next_version_sql("h"),
            history = get_full_address_history_table(),
            removed = is_removed_sql("h"),
            rqa = get_full_rqa_table(),
            ended = is_ended_sql("r.date_fin"),
        ),
        NO_POINT_COLUMNS,
    );
    for row in sqlx::query(&removed)
        .bind(code)
        .bind(name)
        .bind(address.numero)
        .fetch_all(&pool)
        .await?
    {
        rows.push(SourceRow {
            source: "rqa_removed",
            attributes: serde_json::from_str(row.get("attributes"))?,
            coordinates: None,
        });
    }
    // Canada Post municipality names of the postal codes of the RQA addresses of the address
    let postal_codes: Vec<String> = rows
        .iter()
        .filter(|row| row.source == "rqa")
        .filter_map(|row| {
            row.attributes
                .as_array()?
                .iter()
                .find(|attribute| attribute[0] == "code_postal")?[1]
                .as_str()
                .map(format_postal_code_with_space)
        })
        .collect();
    let postal_cities: HashSet<String> =
        postal_city_names(&postal_codes.iter().collect::<Vec<_>>())
            .await?
            .into_values()
            .flatten()
            .collect();
    // Without discriminator, the street of the address is compared without the one of the OSM street
    let section_key = street_key(name, code);
    // The discriminator of the corrected name of its combined street, as in the `official_name` of its OSM street
    // and the `addr:city` of the addresses added to OSM (see `osm_cities`), not the one of its RQA name
    let (corrected, _) = combined_names(code, &HashSet::from([name.to_string()])).await?;
    let section_discriminator = corrected
        .get(name)
        .and_then(|corrected| discriminator(corrected));
    // OSM addresses with the civic number on the street (e.g. an entrance and the points of interest of the
    // building), and the matched one. The `addr:street` has no discriminator: on a street in sections, an OSM
    // address with the civic number is the one of this address when its `addr:city` is the discriminator of its
    // section (`section_discriminator`) or a Canada Post municipality name of the address, else when its closest
    // OSM street is the section of the address; otherwise it is another address, with the same civic number on
    // another section of the street.
    let query = rows_sql(
        &format!(
            "{} t WHERE (municipality_code = $1 AND housenumber = $2::text) OR osm_id = $3",
            get_full_osm_addresses_table()
        ),
        &format!(
            "{POINT_COLUMNS}, t.osm_id, t.street AS street_name, NULLIF(t.city, '') AS city, \
             {} AS section_name",
            osm_street_name_sql("t")
        ),
    );
    for row in sqlx::query(&query)
        .bind(code)
        .bind(address.numero)
        .bind(&address.osm_id)
        .fetch_all(&pool)
        .await?
    {
        let matched = address.osm_id.as_ref() == Some(&row.get::<String, _>("osm_id"));
        let street_name: Option<String> = row.get("street_name");
        let on_street =
            street_name.is_some_and(|street_name| street_key(&street_name, code) == key);
        let same_city = row.get::<Option<String>, _>("city").is_some_and(|city| {
            section_discriminator == Some(city.as_str()) || postal_cities.contains(&city)
        });
        let same_section = row
            .get::<Option<String>, _>("section_name")
            .is_some_and(|section| {
                let section = if name == base {
                    section.split(" (").next().unwrap_or(&section)
                } else {
                    &section
                };
                street_key(section, code) == section_key
            });
        if !matched && !(on_street && (same_city || same_section)) {
            continue;
        }
        let attributes: Option<String> = row.get("attributes");
        let (lon, lat): (Option<f64>, Option<f64>) = (row.get("lon"), row.get("lat"));
        rows.push(SourceRow {
            source: "osm",
            attributes: serde_json::from_str(attributes.as_deref().unwrap_or("[]"))?,
            coordinates: lon.zip(lat).map(|(lon, lat)| [lon, lat]),
        });
    }
    let corrected: Option<String> = sqlx::query_scalar(&format!(
        "SELECT corrected FROM {} c WHERE municipality_code = $1 AND {name} = $2 LIMIT 1",
        get_full_combined_streets_table(),
        name = section_name_sql("c", "rqa_name")
    ))
    .bind(code)
    .bind(rqa_name)
    .fetch_optional(&pool)
    .await?
    .flatten();
    let street = corrected.and_then(|name| parse_street(&name, code).ok());
    Ok(MatchedAddressSources { street, rows })
}
