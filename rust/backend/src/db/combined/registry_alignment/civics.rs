//! Civic numbers of the sources written the same way, to compare them: number and suffix, ex: `12A`

/// SQL of the civic number of a property registry address, null without number, or for several ones (`12 - 14`,
/// `12 - 12B`). Its numeric letters are units (`1749-1` is the unit 1 of 1749), not a suffix.
///
/// * `a` - Alias of the addresses table of the property registry
pub(super) fn unit_civic_sql(a: &str) -> String {
    let (start, end) = (
        suffix_sql(&format!("{a}.address_civic_letter_start")),
        suffix_sql(&format!("{a}.address_civic_letter_end")),
    );
    format!(
        "CASE WHEN {a}.address_civic_number_start > 0 \
         AND COALESCE({a}.address_civic_number_end, 0) <= {a}.address_civic_number_start \
         AND {end} IN ('', {start}) \
         THEN {a}.address_civic_number_start || {start} END"
    )
}

/// SQL of a civic letter of the property registry as a suffix, ex: `A` for `-a`, empty for a unit or without letter
fn suffix_sql(letter: &str) -> String {
    format!(
        "CASE WHEN {letter} ~ '[^-0-9 ]' THEN upper(regexp_replace({letter}, '[- ]', '', 'g')) ELSE '' END"
    )
}

/// SQL of the civic number of a RQA address, null without number. A suffix which is not letters stays apart: `12 1/2`
/// and `12 1` are neither 121/2 nor 121.
///
/// * `a` - Alias of the addresses
pub(super) fn rqa_civic_sql(a: &str) -> String {
    format!(
        "{a}.numero_municipal || CASE WHEN {a}.numero_municipal_suffixe ~ '^ *[A-Za-z]' \
             THEN upper(replace({a}.numero_municipal_suffixe, ' ', '')) \
             ELSE COALESCE(' ' || NULLIF(trim({a}.numero_municipal_suffixe), ''), '') END"
    )
}
