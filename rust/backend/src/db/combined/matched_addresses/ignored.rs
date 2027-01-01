//! Addresses ignored by hand in the address validation (not to combine, e.g. a vacant lot or a lot without a
//! building). An ignored address is a civic number on a street of a municipality, whatever the source address it
//! was ignored on: all its source addresses, with any civic suffix or unit, are ignored with it. Its street name is
//! the one of the address in the address validation: the RQA one with the discriminator of its section, else the
//! property registry one.
//!
//! An ignored address may become a real address later (e.g. a vacant lot built since). A fingerprint of its
//! addresses in each source (see `SOURCES`) is saved with it: once one differs, in any source, the address is to
//! validate again, shown again as not combined with its previous reason and the sources which changed. A source
//! without address has no fingerprint: an address appearing in a source, or leaving it, is a change.
//!
//! The fingerprint of a source is the md5 of the fingerprints of its address rows with the civic number on the
//! street, on any of its sections (the DGEQ and OSM have no discriminator); a property registry civic number range
//! is an address of its first civic number. A row fingerprint is the md5 of the
//! fields describing the address, with the dates of a change on the ground, and without the dates of a change of
//! the data, which change without the address changing:
//!
//! * Property registry (`PR_ROW_VERSION_SQL`): with the year the unit entered the roll (`date_entree`) and the
//!   construction year of its building; without the year of the roll (`anrole`)
//! * RQA (`RQA_ROW_VERSION_SQL`): with the date the address came into effect (`date_creation`); without its
//!   modification date and the diffusion date of its version (Guide d'utilisation du RQA, MRNF,
//!   references/rqa/Guide_d_utilisation_RQA.pdf)
//! * DGEQ (`DGEQ_ROW_VERSION_SQL`): without the update date of its record (`last_update`)
//! * OSM: every tag and the point of the address (see `OsmAddress::version`), any change in OSM being to check

use anyhow::Context;
use md5::{Digest, Md5};
use std::collections::BTreeMap;

use super::*;
use crate::db::combined::address_decisions::{clear_address_action, DecidedAddress};
use crate::db::combined::connection::get_full_combined_ignored_addresses_table;
use crate::db::end_dates::is_ended_sql;
use crate::db::property_registry::connection::get_full_property_registry_table;

/// Sources with a fingerprint of the addresses of an ignored address: property registry, RQA, DGEQ and OSM
const SOURCES: [&str; 4] = ["pr", "rqa", "dgeq", "osm"];

/// Fingerprint of the addresses of an ignored address by source (see `SOURCES`), without the sources having none
type SourceVersions = BTreeMap<String, String>;

/// SQL of the fingerprint of the address `a` of the property registry unit `p`. The value of the building changes
/// with each roll: only whether the unit has one is kept.
const PR_ROW_VERSION_SQL: &str = "md5(ROW(p.id_provinc, ST_AsText(p.geog), p.date_entree, p.code_utilisation, \
     p.land_area_sq_m, p.building_start_date, p.building_start_date_is_estimated, p.building_levels, \
     p.building_flats, p.building_non_flats_spaces, COALESCE(p.value_building, 0) > 0, p.is_ignored, \
     a.address_civic_number_start, a.address_civic_letter_start, a.address_civic_number_end, \
     a.address_civic_letter_end, a.code_generique_adresse, a.code_lien_adresse, a.address_street_name, \
     a.code_orientation_adresse, a.address_app_number)::text)";

/// SQL of the fingerprint of the RQA address `a`
const RQA_ROW_VERSION_SQL: &str = "md5(ROW(a.identifiant_unique_adresse, a.date_creation, \
     a.numero_municipal_suffixe, a.numero_unite, a.type_unite, a.code_postal, a.odonyme_recompose_normal, \
     a.discriminant_odonyme, a.etat, a.code_utilisation, a.categorie, a.nombre_unite, a.numero_lot, \
     a.matricule_unite_evaluation, a.caracteristique_adresse, ST_AsText(a.geog))::text)";

/// SQL of the fingerprint of a DGEQ address of the DGEQ addresses view
const DGEQ_ROW_VERSION_SQL: &str =
    "md5(ROW(civic_number_suffix, unit_number, unit_number_suffix, postal_code)::text)";

/// Address ignored by hand
#[derive(Debug, PartialEq)]
pub(super) struct IgnoredAddress {
    pub(super) reason: Option<String>,
    /// Sources (see `SOURCES`) whose addresses changed since it was ignored: to validate again when not empty
    pub(super) changed_sources: Vec<&'static str>,
}

impl IgnoredAddress {
    /// Whether the address is to validate again: one of its sources changed since it was ignored
    pub(super) fn to_revalidate(&self) -> bool {
        !self.changed_sources.is_empty()
    }
}

/// Addresses of a municipality ignored by hand
#[derive(Debug, Default)]
pub(super) struct IgnoredAddresses {
    addresses: Vec<IgnoredAddress>,
    /// Index in `addresses` by street name or street key, and civic number
    index: HashMap<(String, i32), usize>,
}

impl IgnoredAddresses {
    fn add(&mut self, name: String, key: String, civic: i32, address: IgnoredAddress) {
        self.index.insert((name, civic), self.addresses.len());
        self.index.insert((key, civic), self.addresses.len());
        self.addresses.push(address);
    }

    /// The ignored address of a civic number on a street, by its street name in a source, else by one of its
    /// street keys
    pub(super) fn find(&self, name: &str, keys: &[String], civic: i32) -> Option<&IgnoredAddress> {
        std::iter::once(name)
            .chain(keys.iter().map(String::as_str))
            .find_map(|street| self.index.get(&(street.to_string(), civic)))
            .map(|&index| &self.addresses[index])
    }
}

/// Street name without its discriminator in parentheses, as the RQA writes it (e.g. `Chemin Central
/// (Cap-aux-Meules)`)
fn base_name(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

/// Fingerprint of a source from those of its address rows (see the module documentation), whatever their order;
/// none without row
fn source_version(mut row_versions: Vec<String>) -> Option<String> {
    if row_versions.is_empty() {
        return None;
    }
    row_versions.sort();
    row_versions.dedup();
    Some(hex::encode(Md5::digest(row_versions.join(","))))
}

/// Sources whose fingerprint differs between the saved and the current ones, a source without address having none
fn changed_sources(saved: &SourceVersions, current: &SourceVersions) -> Vec<&'static str> {
    SOURCES
        .into_iter()
        .filter(|source| saved.get(*source) != current.get(*source))
        .collect()
}

/// Row fingerprints of a source by street key and civic number
type RowVersions = HashMap<(String, i32), Vec<String>>;

/// Current fingerprints by source of each address (street name, civic number) of the municipality
async fn source_versions(code: i32, addresses: &[(String, i32)]) -> Result<Vec<SourceVersions>> {
    let mut civics: Vec<i32> = addresses.iter().map(|(_, civic)| *civic).collect();
    civics.sort_unstable();
    civics.dedup();
    if civics.is_empty() {
        return Ok(vec![]);
    }
    let pool = get_shared_pool().await;
    // Parsing a street name is costly: one key per distinct name
    let mut keys: HashMap<String, String> = HashMap::new();
    let mut key_of = |name: &str| {
        keys.entry(name.to_string())
            .or_insert_with_key(|name| street_key(name, code))
            .clone()
    };

    // Property registry: the units of a street are those of its property registry names. A civic number range is
    // an address of its first civic number, as in the address validation. `= ANY` and not `unnest`: see
    // `pr_addresses`
    let pr_names = get_pr_names_by_key(code).await?;
    let pr_ids: HashMap<String, Vec<String>> = sqlx::query_as(&format!(
        "SELECT street_name, id_provincs FROM {} WHERE municipality_code = $1",
        get_full_pr_street_names_view()
    ))
    .bind(code)
    .fetch_all(&pool)
    .await?
    .into_iter()
    .collect();
    let pr_rows: Vec<(String, i32, String)> = sqlx::query_as(&format!(
        "SELECT a.id_provinc, a.address_civic_number_start, {PR_ROW_VERSION_SQL} \
         FROM {} a JOIN {} p ON p.id_provinc = a.id_provinc \
         WHERE a.code_int = $1 AND a.address_civic_number_start = ANY($2::int[])",
        get_full_pr_addresses_table(),
        get_full_property_registry_table()
    ))
    .bind(code)
    .bind(&civics)
    .fetch_all(&pool)
    .await?;

    // RQA and DGEQ: `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let mut rqa = RowVersions::new();
    let rqa_rows: Vec<(String, i32, String)> = sqlx::query_as(&format!(
        "SELECT {name}, a.numero_municipal, {RQA_ROW_VERSION_SQL} FROM {table} a {section} \
         WHERE a.municipality_code = $1 AND NOT {ended} \
         AND a.numero_municipal IN (SELECT unnest($2::int[])) AND a.odonyme_recompose_normal IS NOT NULL",
        ended = is_ended_sql("a.date_fin"),
        name = rqa_section_name_sql("a"),
        section = rqa_section_join_sql("a", "$1"),
        table = get_full_rqa_table(),
    ))
    .bind(code)
    .bind(&civics)
    .fetch_all(&pool)
    .await?;
    for (name, civic, version) in rqa_rows {
        let key = (key_of(base_name(&name)), civic);
        rqa.entry(key).or_default().push(version);
    }
    let mut dgeq = RowVersions::new();
    let dgeq_rows: Vec<(String, i32, String)> = sqlx::query_as(&format!(
        "SELECT DISTINCT dgeq_odonym_street_name, civic_number, {DGEQ_ROW_VERSION_SQL} FROM {} \
         WHERE municipality_code = $1 AND civic_number IN (SELECT unnest($2::int[])) \
         AND dgeq_odonym_street_name IS NOT NULL",
        get_full_dgeq_addresses_view()
    ))
    .bind(code)
    .bind(&civics)
    .fetch_all(&pool)
    .await?;
    for (name, civic, version) in dgeq_rows {
        dgeq.entry((key_of(&name), civic))
            .or_default()
            .push(version);
    }
    let osm = osm_addresses(code, &civics).await?;

    Ok(addresses
        .iter()
        .map(|(name, civic)| {
            let (key, base) = (key_of(name), key_of(base_name(name)));
            let pr_units: HashSet<&String> = [&key, &base]
                .into_iter()
                .filter_map(|key| pr_names.get(key))
                .flatten()
                .chain([name])
                .filter_map(|pr_name| pr_ids.get(pr_name))
                .flatten()
                .collect();
            let pr = pr_rows
                .iter()
                .filter(|(id, start, _)| pr_units.contains(id) && start == civic)
                .map(|(.., version)| version.clone())
                .collect();
            // With a civic suffix of one letter, an address of its own in OSM (see `OsmIndex::by_suffix`)
            let osm = osm
                .by_base_key
                .get(&(base.clone(), *civic))
                .into_iter()
                .flatten()
                .chain(
                    osm.by_suffix
                        .iter()
                        .filter(|((street, suffix_civic, _), _)| {
                            suffix_civic == civic && (*street == key || *street == base)
                        })
                        .flat_map(|(_, addresses)| addresses),
                )
                .map(|address| address.version.clone())
                .collect();
            let by_base = |rows: &RowVersions| rows.get(&(base.clone(), *civic)).cloned();
            [
                source_version(pr),
                source_version(by_base(&rqa).unwrap_or_default()),
                source_version(by_base(&dgeq).unwrap_or_default()),
                source_version(osm),
            ]
            .into_iter()
            .zip(SOURCES)
            .filter_map(|(version, source)| Some((source.to_string(), version?)))
            .collect()
        })
        .collect())
}

/// Addresses of the municipality ignored by hand, with the sources which changed since. One ignored before the
/// fingerprints has none: its current ones are saved.
pub(super) async fn ignored_addresses(code: i32) -> Result<IgnoredAddresses> {
    let pool = get_shared_pool().await;
    let table = get_full_combined_ignored_addresses_table();
    let rows: Vec<(String, i32, Option<String>, Option<String>)> = sqlx::query_as(&format!(
        "SELECT street_name, civic_number, reason, source_versions::text FROM {table} \
         WHERE municipality_code = $1"
    ))
    .bind(code)
    .fetch_all(&pool)
    .await?;
    let addresses: Vec<(String, i32)> = rows
        .iter()
        .map(|(name, civic, ..)| (name.clone(), *civic))
        .collect();
    let mut ignored = IgnoredAddresses::default();
    for ((name, civic, reason, saved), current) in rows
        .into_iter()
        .zip(source_versions(code, &addresses).await?)
    {
        let changed_sources = match saved {
            Some(saved) => changed_sources(&serde_json::from_str(&saved)?, &current),
            None => {
                sqlx::query(&format!(
                    "UPDATE {table} SET source_versions = $4::jsonb \
                     WHERE municipality_code = $1 AND street_name = $2 AND civic_number = $3"
                ))
                .bind(code)
                .bind(&name)
                .bind(civic)
                .bind(serde_json::to_string(&current)?)
                .execute(&pool)
                .await?;
                vec![]
            }
        };
        let key = street_key(&name, code);
        let address = IgnoredAddress {
            reason,
            changed_sources,
        };
        ignored.add(name, key, civic, address);
    }
    Ok(ignored)
}

/// Municipality code, street name in the address validation and civic number of a source address: the RQA street
/// name with the discriminator of its section (see `rqa_section_name_sql`), or the property registry street name;
/// none for an unknown address
async fn ignored_key(address: &DecidedAddress) -> Result<Option<(i32, String, i32)>> {
    let pool = get_shared_pool().await;
    match address {
        DecidedAddress::Pr(pr) => {
            let code: Option<(i32,)> = sqlx::query_as(&format!(
                "SELECT code_int FROM {} WHERE id_provinc = $1 AND code_int IS NOT NULL",
                get_full_property_registry_table()
            ))
            .bind(&pr.id_provinc)
            .fetch_optional(&pool)
            .await?;
            Ok(code.map(|(code,)| (code, pr.odonyme.clone(), pr.numero)))
        }
        DecidedAddress::Rqa {
            identifiant_unique_adresse: id,
        } => Ok(sqlx::query_as(&format!(
            "SELECT a.municipality_code, {name}, a.numero_municipal FROM {table} a {section} \
             WHERE a.identifiant_unique_adresse = $1 AND a.municipality_code IS NOT NULL \
             AND a.numero_municipal IS NOT NULL AND a.odonyme_recompose_normal IS NOT NULL",
            name = rqa_section_name_sql("a"),
            section = rqa_section_join_sql(
                "a",
                &format!(
                    "(SELECT municipality_code FROM {} WHERE identifiant_unique_adresse = $1)",
                    get_full_rqa_table()
                )
            ),
            table = get_full_rqa_table(),
        ))
        .bind(id)
        .fetch_optional(&pool)
        .await?),
    }
}

/// Whether two street names of an ignored address are the same street: they have the same street key, or the
/// same one without discriminator when one of them has no discriminator. The property registry has no
/// discriminator: its name is the street on any of its sections. Two names with different discriminators are two
/// sections of a street, each with its own civic numbers.
fn is_same_ignored_street(name: &str, other_name: &str, code: i32) -> bool {
    let (base, other_base) = (base_name(name), base_name(other_name));
    street_key(name, code) == street_key(other_name, code)
        || ((base == name || other_base == other_name)
            && street_key(base, code) == street_key(other_base, code))
}

/// Delete the ignored addresses of a civic number on a street, saved with any of its names (see
/// `is_same_ignored_street`)
///
/// Returns the reason of one of them, if any.
async fn delete_ignored(
    connection: &mut sqlx::PgConnection,
    code: i32,
    name: &str,
    civic: i32,
) -> Result<Option<String>> {
    let table = get_full_combined_ignored_addresses_table();
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT street_name, reason FROM {table} WHERE municipality_code = $1 AND civic_number = $2"
    ))
    .bind(code)
    .bind(civic)
    .fetch_all(&mut *connection)
    .await?;
    let mut previous_reason = None;
    for (saved_name, reason) in rows {
        if !is_same_ignored_street(name, &saved_name, code) {
            continue;
        }
        sqlx::query(&format!(
            "DELETE FROM {table} WHERE municipality_code = $1 AND street_name = $2 AND civic_number = $3"
        ))
        .bind(code)
        .bind(&saved_name)
        .bind(civic)
        .execute(&mut *connection)
        .await?;
        previous_reason = previous_reason.or(reason);
    }
    Ok(previous_reason)
}

/// What becomes of the OSM addresses of an ignored address
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::db::combined) enum OsmAfterIgnore {
    Kept,
    /// The editor removes them once the address is ignored: their removal is not a change to validate. Until the OSM
    /// data is imported again, the address is to validate again.
    Removed,
}

/// Ignore the civic number of a source address on its street, in every source, with the current fingerprints of
/// its sources; the action of the decision on the source address is removed (see `clear_address_action`).
/// Ignoring it again, e.g. once validated again, saves its new fingerprints.
///
/// * `address` - Source address the civic number is ignored on
/// * `reason` - Optional reason, the previous one being kept without it
/// * `osm` - Whether its OSM addresses are part of the fingerprints
pub(in crate::db::combined) async fn ignore_address(
    address: &DecidedAddress,
    reason: Option<&str>,
    osm: OsmAfterIgnore,
) -> Result<()> {
    let (code, name, civic) = ignored_key(address).await?.context("Address not found")?;
    let mut versions = source_versions(code, &[(name.clone(), civic)])
        .await?
        .pop()
        .unwrap_or_default();
    if osm == OsmAfterIgnore::Removed {
        versions.remove("osm");
    }
    // In one transaction: a failure must not leave the address without its previous ignored row. The address can
    // be ignored at the same time on another of its source addresses (e.g. all the units of a civic number), which
    // inserts the same row: the last one updates it.
    let mut transaction = get_shared_pool().await.begin().await?;
    let previous_reason = delete_ignored(&mut transaction, code, &name, civic).await?;
    sqlx::query(&format!(
        "INSERT INTO {} AS t (municipality_code, street_name, civic_number, reason, source_versions) \
         VALUES ($1, $2, $3, COALESCE(NULLIF(TRIM($4), ''), $5), $6::jsonb) \
         ON CONFLICT (municipality_code, street_name, civic_number) DO UPDATE \
         SET reason = COALESCE(EXCLUDED.reason, t.reason), source_versions = EXCLUDED.source_versions",
        get_full_combined_ignored_addresses_table()
    ))
    .bind(code)
    .bind(&name)
    .bind(civic)
    .bind(reason)
    .bind(previous_reason)
    .bind(serde_json::to_string(&versions)?)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    clear_address_action(address).await
}

/// No longer ignore the civic number of a source address on its street; nothing for an unknown address
pub(in crate::db::combined) async fn unignore_address(address: &DecidedAddress) -> Result<()> {
    if let Some((code, name, civic)) = ignored_key(address).await? {
        // In one transaction: the address may be saved with several of its names
        let mut transaction = get_shared_pool().await.begin().await?;
        delete_ignored(&mut transaction, code, &name, civic).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// Addresses ignored by hand in every municipality, whether their sources changed since or not: street name and reason
/// by municipality code and civic number
pub(in crate::db::combined) struct IgnoredReasons(HashMap<(i32, i32), Vec<IgnoredStreet>>);

/// Street name and reason of an ignored address
type IgnoredStreet = (String, Option<String>);

impl IgnoredReasons {
    pub(in crate::db::combined) async fn load() -> Result<Self> {
        let rows: Vec<(i32, i32, String, Option<String>)> = sqlx::query_as(&format!(
            "SELECT municipality_code, civic_number, street_name, reason FROM {}",
            get_full_combined_ignored_addresses_table()
        ))
        .fetch_all(&get_shared_pool().await)
        .await?;
        let mut by_civic: HashMap<(i32, i32), Vec<IgnoredStreet>> = HashMap::new();
        for (code, civic, name, reason) in rows {
            by_civic
                .entry((code, civic))
                .or_default()
                .push((name, reason));
        }
        Ok(Self(by_civic))
    }

    /// Municipality codes and civic numbers having an ignored address
    pub(in crate::db::combined) fn codes_and_civics(&self) -> (Vec<i32>, Vec<i32>) {
        self.0.keys().copied().unzip()
    }

    /// Reason of an ignored address, None when it is not ignored. An address ignored on a section of a street, with its
    /// discriminator, is only found by a name with this discriminator: the number can exist on another section.
    ///
    /// * `names` - Names of its street, in its source and as combined
    pub(in crate::db::combined) fn find(
        &self,
        code: i32,
        names: &[&str],
        civic: i32,
    ) -> Option<&Option<String>> {
        let (_, reason) = self.0.get(&(code, civic))?.iter().find(|(saved, _)| {
            let (saved_key, is_section) = (street_key(saved, code), base_name(saved) != saved);
            names.iter().any(|name| {
                street_key(name, code) == saved_key
                    || (!is_section && street_key(base_name(name), code) == saved_key)
            })
        })?;
        Some(reason)
    }
}

/// Give the reports on source addresses ignored by hand their decision (`decision`) and its reason
/// (`raison_decision`): the decision saved on the source address has no action, an ignored address being saved
/// apart (see `ignore_address`)
///
/// * `code` - Municipality of the reports
/// * `reports` - GeoJSON features of the reports
/// * `reported_address` - Source address of a report from its properties, none for a report without decision
pub(in crate::db) async fn set_ignored_decisions(
    code: i32,
    reports: &mut [Value],
    reported_address: impl Fn(&Value) -> Option<DecidedAddress>,
) -> Result<()> {
    let ignored: Vec<(String, i32, Option<String>)> = sqlx::query_as(&format!(
        "SELECT street_name, civic_number, reason FROM {} WHERE municipality_code = $1",
        get_full_combined_ignored_addresses_table()
    ))
    .bind(code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    if ignored.is_empty() {
        return Ok(());
    }
    for report in reports {
        let properties = &mut report["properties"];
        let Some(address) = reported_address(properties) else {
            continue;
        };
        let Some((_, name, civic)) = ignored_key(&address).await? else {
            continue;
        };
        let found = ignored.iter().find(|(ignored_name, ignored_civic, _)| {
            *ignored_civic == civic && is_same_ignored_street(&name, ignored_name, code)
        });
        if let Some((.., reason)) = found {
            properties["decision"] = json!(AddressAction::Ignore);
            properties["raison_decision"] = json!(reason);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(sources: &[(&str, &str)]) -> SourceVersions {
        sources
            .iter()
            .map(|(source, version)| (source.to_string(), version.to_string()))
            .collect()
    }

    #[test]
    fn test_ignored_reasons_find() {
        let code = 65005;
        let street = |name: &str| (name.to_string(), Some(name.to_string()));
        let ignored = IgnoredReasons(HashMap::from([
            ((code, 12), vec![street("Rue Bach")]),
            ((code, 14), vec![street("1re Rue (Est)")]),
        ]));
        // (description, code, names, civic number, name of the street found)
        let cases: [(_, _, &[&str], _, _); 8] = [
            ("same name", code, &["Rue Bach"], 12, Some("Rue Bach")),
            ("same street", code, &["Rue BACH"], 12, Some("Rue Bach")),
            (
                "section of a street ignored without section",
                code,
                &["Rue Bach (Est)"],
                12,
                Some("Rue Bach"),
            ),
            (
                "section by its combined name",
                code,
                &["Rue 1RE", "1re Rue (Est)"],
                14,
                Some("1re Rue (Est)"),
            ),
            ("section not known", code, &["1re Rue"], 14, None),
            ("other section", code, &["1re Rue (Ouest)"], 14, None),
            ("other number", code, &["Rue Bach"], 14, None),
            ("other municipality", 66023, &["Rue Bach"], 12, None),
        ];
        for (description, code, names, civic, expected) in cases {
            let found = ignored.find(code, names, civic);
            assert_eq!(
                found,
                expected.map(|name| Some(name.to_string())).as_ref(),
                "{description}"
            );
        }
    }

    #[test]
    fn test_is_same_ignored_street() {
        // (description, name, other name, expected)
        let cases = [
            ("same name", "Route 199", "Route 199", true),
            (
                "same name written differently",
                "Chemin de l'Église",
                "chemin de l'eglise",
                true,
            ),
            (
                "same section",
                "Route 199 (Fatima)",
                "Route 199 (Fatima)",
                true,
            ),
            (
                "two sections of a street",
                "Route 199 (Fatima)",
                "Route 199 (Havre-Aubert)",
                false,
            ),
            (
                "section and name without discriminator",
                "Route 199 (Fatima)",
                "Route 199",
                true,
            ),
            (
                "name without discriminator and section",
                "Route 199",
                "Route 199 (Havre-Aubert)",
                true,
            ),
            ("other street", "Route 199", "Chemin des Caps", false),
            (
                "other street with the same discriminator",
                "Route 199 (Fatima)",
                "Chemin des Caps (Fatima)",
                false,
            ),
        ];
        for (description, name, other_name, expected) in cases {
            assert_eq!(
                is_same_ignored_street(name, other_name, 1023),
                expected,
                "{description}"
            );
            assert_eq!(
                is_same_ignored_street(other_name, name, 1023),
                expected,
                "{description}, reversed"
            );
        }
    }

    #[test]
    fn test_source_version() {
        let rows = |versions: &[&str]| versions.iter().map(|v| v.to_string()).collect();
        assert_eq!(source_version(rows(&[])), None, "no row");
        // (description, rows, other rows, whether they have the same fingerprint)
        let cases = [
            (
                "same rows in another order",
                vec!["a", "b"],
                vec!["b", "a"],
                true,
            ),
            ("a row repeated", vec!["a", "b"], vec!["a", "b", "a"], true),
            ("a row added", vec!["a"], vec!["a", "b"], false),
            ("a row changed", vec!["a", "b"], vec!["a", "c"], false),
        ];
        for (description, first, second, same) in cases {
            let (first, second) = (source_version(rows(&first)), source_version(rows(&second)));
            assert!(first.is_some(), "{description}");
            assert_eq!(first == second, same, "{description}");
        }
    }

    #[test]
    fn test_changed_sources() {
        // (description, saved fingerprints, current fingerprints, expected changed sources)
        let cases = [
            (
                "nothing changed",
                vec![("rqa", "1")],
                vec![("rqa", "1")],
                vec![],
            ),
            ("no source", vec![], vec![], vec![]),
            (
                "a source changed",
                vec![("pr", "1"), ("rqa", "1")],
                vec![("pr", "1"), ("rqa", "2")],
                vec!["rqa"],
            ),
            (
                "an address added in a source",
                vec![("rqa", "1")],
                vec![("rqa", "1"), ("osm", "1")],
                vec!["osm"],
            ),
            (
                "the addresses of a source removed",
                vec![("rqa", "1"), ("dgeq", "1")],
                vec![("rqa", "1")],
                vec!["dgeq"],
            ),
            (
                "every source changed",
                vec![("pr", "1"), ("rqa", "1"), ("dgeq", "1"), ("osm", "1")],
                vec![("pr", "2"), ("rqa", "2"), ("dgeq", "2"), ("osm", "2")],
                vec!["pr", "rqa", "dgeq", "osm"],
            ),
        ];
        for (description, saved, current, expected) in cases {
            assert_eq!(
                changed_sources(&versions(&saved), &versions(&current)),
                expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_find_ignored_address() {
        let ignored_address = |reason: &str| IgnoredAddress {
            reason: Some(reason.to_string()),
            changed_sources: vec![],
        };
        let mut ignored = IgnoredAddresses::default();
        ignored.add(
            "Chemin Principal".to_string(),
            "chemin principal".to_string(),
            12,
            ignored_address("by name"),
        );
        ignored.add(
            "Chemin Head".to_string(),
            "chemin head".to_string(),
            12,
            ignored_address("other street"),
        );
        let keys = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect::<Vec<_>>();
        // (description, street name, street keys, civic number, expected reason)
        let cases = [
            (
                "by its street name",
                "Chemin Principal",
                keys(&[]),
                12,
                Some("by name"),
            ),
            (
                "by a street key, with another name",
                "CHEMIN PRINCIPAL",
                keys(&["chemin du nord", "chemin principal"]),
                12,
                Some("by name"),
            ),
            (
                "the street name before the keys",
                "Chemin Head",
                keys(&["chemin principal"]),
                12,
                Some("other street"),
            ),
            (
                "another civic number",
                "Chemin Principal",
                keys(&["chemin principal"]),
                14,
                None,
            ),
            (
                "another street",
                "Chemin Wide",
                keys(&["chemin wide"]),
                12,
                None,
            ),
        ];
        for (description, name, keys, civic, expected) in cases {
            assert_eq!(
                ignored
                    .find(name, &keys, civic)
                    .and_then(|address| address.reason.as_deref()),
                expected,
                "{description}"
            );
        }
    }
}
