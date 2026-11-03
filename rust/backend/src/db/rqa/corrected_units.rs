//! Corrections of the units and civic suffixes of the RQA addresses. A civic suffix is a letter (38A) or a
//! fraction (38½, 38 1/2). A number is a unit: some units are in the civic suffix, e.g. unit 1 of 38 Chemin Park in
//! `numero_municipal_suffixe` (`38` `1`), which would read 381. Any other suffix (e.g. B6) is invalid until a
//! unit or suffix decision is taken by hand on the address (see `address_decisions`).

use crate::db::combined::connection::get_full_combined_address_decisions_table;

/// Civic suffix of a RQA address taken as is: a letter or a fraction
const VALID_SUFFIX: &str = "'^([A-Za-z]|½|[0-9]+/[0-9]+)$'";
/// Civic suffix written right after the civic number: a letter or ½
const GLUED_SUFFIX: &str = "'^([A-Za-z]|½)$'";
/// Civic suffix of a RQA address which is a unit
const NUMERIC_SUFFIX: &str = "'^[0-9]+$'";

/// SQL of the decision (`action`) taken by hand on a RQA address of the table alias `a`, empty when none (not
/// null, which would make the conditions comparing it null)
pub fn decision_sql(a: &str) -> String {
    format!(
        "COALESCE((SELECT action::text FROM {} WHERE source = 'rqa' \
         AND source_id = {a}.identifiant_unique_adresse), '')",
        get_full_combined_address_decisions_table()
    )
}

/// SQL of whether the civic suffix of a RQA address of the table alias `a` is neither a letter, a fraction nor
/// a number (e.g. B6), whatever the decision taken on it
pub fn invalid_suffix_sql(a: &str) -> String {
    format!(
        "({a}.numero_municipal_suffixe !~ {VALID_SUFFIX} AND {a}.numero_municipal_suffixe !~ {NUMERIC_SUFFIX})"
    )
}

/// SQL of whether the civic suffix of a RQA address of the table alias `a` is a unit: a number, or an invalid
/// suffix with the `unit` decision
fn suffix_is_unit_sql(a: &str) -> String {
    format!(
        "({a}.numero_municipal_suffixe ~ {NUMERIC_SUFFIX} OR {invalid} AND {decision} = 'unit')",
        invalid = invalid_suffix_sql(a),
        decision = decision_sql(a)
    )
}

/// SQL of the unit of a RQA address of the table alias `a`: `numero_unite`, else its civic suffix when a unit
pub fn unit_sql(a: &str) -> String {
    format!(
        "COALESCE({a}.numero_unite, CASE WHEN {} THEN {a}.numero_municipal_suffixe END)",
        suffix_is_unit_sql(a)
    )
}

/// SQL of the civic suffix of a RQA address of the table alias `a`: a letter, a fraction, or an invalid suffix
/// with the `suffix` decision; null otherwise (a unit, see `unit_sql`, or an invalid suffix to validate)
pub fn civic_suffix_sql(a: &str) -> String {
    format!(
        "CASE WHEN {a}.numero_municipal_suffixe ~ {VALID_SUFFIX} OR {invalid} AND {decision} = 'suffix' \
         THEN {a}.numero_municipal_suffixe END",
        invalid = invalid_suffix_sql(a),
        decision = decision_sql(a)
    )
}

/// SQL of the civic suffix of a RQA address of the table alias `a` to show: its civic suffix unless a unit,
/// an invalid suffix to validate included
pub fn shown_suffix_sql(a: &str) -> String {
    format!(
        "CASE WHEN NOT {} THEN {a}.numero_municipal_suffixe END",
        suffix_is_unit_sql(a)
    )
}

/// SQL of the civic number of a RQA address of the table alias `a` with its shown suffix (see
/// `shown_suffix_sql`): a letter or ½ right after the number (38A, 38½), another suffix after a space (38 1/2,
/// 38 B6)
pub fn civic_with_suffix_sql(a: &str) -> String {
    format!(
        "CONCAT({a}.numero_municipal, CASE WHEN {suffix} ~ {GLUED_SUFFIX} THEN {suffix} \
         ELSE ' ' || {suffix} END)",
        suffix = shown_suffix_sql(a)
    )
}
