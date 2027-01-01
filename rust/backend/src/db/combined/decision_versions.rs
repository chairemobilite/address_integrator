//! Versions of the source addresses of the decisions taken by hand (see `address_decisions`). The version of the
//! source address is saved with the decision: a postponed address (e.g. a building under construction, or an
//! address not yet in the RQA) whose source changed since is to validate again, shown again as not combined with
//! its previous reason. So is an address postponed for a year (see `POSTPONEMENT_SQL`), even without change, and a RQA address accepted without property registry address, or whose point was moved
//! by hand (see `move_rqa_address`): the RQA may have corrected it.
//!
//! * RQA address: its modification date (`date_modification` of the RQA), none once it is no longer current
//! * Property registry address: a fingerprint of the fields of its unit used by the address validation (point, use,
//!   building, flats, ignored) and of its addresses, the property registry having no modification date by unit
//!
//! The version of an OSM address accepted as it is by hand is saved the same way (see `AddressAction::ForceOsm`):
//! the OSM address is compared with its combined address again once it changes.
//!
//! * OSM address: a fingerprint of the rows of its OSM element (see `osm_version_sql`)

use crate::db::end_dates::is_ended_sql;
use crate::db::openstreetmap::connection::get_full_addresses_table as get_full_osm_addresses_table;
use crate::db::property_registry::connection::{
    get_full_addresses_table as get_full_pr_addresses_table, get_full_property_registry_table,
};
use crate::db::rqa::connection::get_full_addresses_table as get_full_rqa_table;

/// SQL of the version of the current RQA address with the `identifiant_unique_adresse` `id` (a SQL expression):
/// the epoch of its modification date (0 without date), null when it is no longer current
fn rqa_version_sql(id: &str) -> String {
    format!(
        "(SELECT COALESCE(extract(epoch FROM r.date_modification)::bigint, 0)::text FROM {} r \
         WHERE r.identifiant_unique_adresse = {id} AND NOT {})",
        get_full_rqa_table(),
        is_ended_sql("r.date_fin")
    )
}

/// SQL of the version of the property registry unit with the `id_provinc` `id` (a SQL expression): the md5 of the
/// fields of the unit and of its addresses, null when the unit no longer exists
fn pr_version_sql(id: &str) -> String {
    format!(
        "(SELECT md5(concat_ws('|', ST_AsText(p.geog), p.code_utilisation, p.value_building, p.building_flats, \
         p.is_ignored, (SELECT string_agg(s.address, ';' ORDER BY s.address) FROM (SELECT concat_ws(',', \
         a.address_civic_number_start, a.address_civic_number_end, a.address_civic_letter_start, \
         a.address_civic_letter_end, a.address_app_number, a.code_generique_adresse, a.code_lien_adresse, \
         a.address_street_name, a.code_orientation_adresse) AS address \
         FROM {addresses} a WHERE a.id_provinc = p.id_provinc) s))) FROM {units} p WHERE p.id_provinc = {id})",
        addresses = get_full_pr_addresses_table(),
        units = get_full_property_registry_table(),
    )
}

/// SQL of the version of the OSM element of the OSM address of the table alias `a`: the md5 of its row, without
/// its row id and timestamps, any change of its tags or point changing it. An OSM element with a list of civic
/// numbers or units (`310;310A`) has one row per address, with the same `osm_id`: its version is then the md5 of
/// the sorted md5 of its rows, the same for each of its addresses.
pub fn osm_version_sql(a: &str) -> String {
    format!(
        "(SELECT CASE WHEN count(*) = 1 THEN min(v.fingerprint) \
             ELSE md5(string_agg(v.fingerprint, ',' ORDER BY v.fingerprint)) END \
         FROM (SELECT md5((to_jsonb(e) - 'id' - 'created_at' - 'updated_at')::text) AS fingerprint \
             FROM {osm} e WHERE e.osm_id = {a}.osm_id) v)",
        osm = get_full_osm_addresses_table(),
    )
}

/// SQL of the current version of the source address `source` (`pr` or `rqa`) with the id `id` (SQL expressions)
pub fn source_version_sql(source: &str, id: &str) -> String {
    format!(
        "CASE {source} WHEN 'pr' THEN {} ELSE {} END",
        pr_version_sql(id),
        rqa_version_sql(id)
    )
}

/// SQL interval after which a postponed address is to validate again, even when its source did not change (chosen by us)
const POSTPONEMENT_SQL: &str = "interval '1 year'";

/// SQL of whether the decision of the table alias `d` is on an address postponed for more than `POSTPONEMENT_SQL`, or
/// whose source changed since (or with no saved version), to validate again: a postponed address, a RQA address accepted without property registry address or
/// one whose point was moved by hand; false without decision. The current version of the source is read for these
/// decisions only: for a property registry address, it is a lookup in the property registry, which can be remote.
pub fn revalidate_sql(d: &str) -> String {
    format!(
        "CASE WHEN {d}.action = 'postpone' AND {d}.postponed_at <= now() - {POSTPONEMENT_SQL} THEN true \
         WHEN {d}.action IN ('postpone', 'accept_without_pr') OR {d}.moved_geog IS NOT NULL \
         THEN {d}.source_version IS DISTINCT FROM {} ELSE false END",
        source_version_sql(&format!("{d}.source"), &format!("{d}.source_id"))
    )
}
