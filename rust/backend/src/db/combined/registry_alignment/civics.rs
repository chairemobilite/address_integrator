//! Civic numbers and street names of the sources written the same way, to compare them: number and suffix, ex: `12A`

use crate::db::property_registry::connection::get_schema as get_pr_schema;

/// Civic numbers of an address of the property registry
#[derive(sqlx::FromRow)]
pub(super) struct UnitNumbers {
    /// None for several ones, see `unit_civic_sql`
    pub(super) civic: Option<String>,
    first_number: i32,
    last_number: i32,
}

impl UnitNumbers {
    /// Whether the civic number is one of this address. The numbers of a range have the parity of its start, as in
    /// `matched_addresses::CivicRange`.
    pub(super) fn has(&self, civic: &str) -> bool {
        if let Some(own) = &self.civic {
            return own == civic;
        }
        let digits = civic.trim_end_matches(|character: char| !character.is_ascii_digit());
        digits.parse::<i32>().is_ok_and(|number| {
            (self.first_number..=self.last_number).contains(&number)
                && (number - self.first_number) % 2 == 0
        })
    }
}

/// SQL of the columns of `UnitNumbers`, for an address with a number
///
/// * `a` - Alias of the addresses table of the property registry
pub(super) fn unit_numbers_columns(a: &str) -> String {
    format!(
        "{} AS civic, {a}.address_civic_number_start AS first_number, \
         GREATEST({a}.address_civic_number_start, {a}.address_civic_number_end) AS last_number",
        unit_civic_sql(a)
    )
}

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

/// SQL of the civic numbers of a property registry address: the one of `unit_civic_sql`, or else the first and the last
/// ones, ex: `{12,14}`, `{12,12B}`, empty without number
///
/// * `a` - Alias of the addresses table of the property registry
pub(super) fn unit_civics_sql(a: &str) -> String {
    let civic = unit_civic_sql(a);
    let (start, end) = (
        suffix_sql(&format!("{a}.address_civic_letter_start")),
        suffix_sql(&format!("{a}.address_civic_letter_end")),
    );
    format!(
        "CASE WHEN {a}.address_civic_number_start > 0 THEN \
             CASE WHEN {civic} IS NOT NULL THEN ARRAY[{civic}] \
             ELSE ARRAY[{a}.address_civic_number_start || {start}, \
                 COALESCE({a}.address_civic_number_end, {a}.address_civic_number_start) || {end}] END \
         ELSE ARRAY[]::text[] END"
    )
}

/// SQL of what is before the street name in a property registry address: its apartment and its civic numbers, ex:
/// `407 575`, `12A`, `12 - 14`, `12-1 - 12-4` for the units 1 to 4 of 12, empty without them
///
/// * `a` - Alias of the addresses table of the property registry
pub(super) fn unit_number_text_sql(a: &str) -> String {
    let with_letter = |number: String, letter: String| {
        format!(
            "{number} || COALESCE(CASE WHEN {letter} ~ '[^-0-9 ]' THEN {} ELSE '-' || ltrim({letter}, '- ') END, '')",
            suffix_sql(&letter)
        )
    };
    let start = with_letter(
        format!("{a}.address_civic_number_start"),
        format!("{a}.address_civic_letter_start"),
    );
    let end = with_letter(
        format!("COALESCE({a}.address_civic_number_end, {a}.address_civic_number_start)"),
        format!("{a}.address_civic_letter_end"),
    );
    format!(
        "concat_ws(' ', {a}.address_app_number, CASE WHEN {a}.address_civic_number_start > 0 THEN \
         concat_ws(' - ', {start}, CASE WHEN {a}.address_civic_number_end IS NOT NULL \
             OR {a}.address_civic_letter_end IS NOT NULL THEN NULLIF({end}, {start}) END) END)"
    )
}

/// SQL of the street name of a property registry address, as in the `pr_name` of the combined streets, with the joins
/// it needs
///
/// * `a` - Alias of the addresses table of the property registry
/// * Returns the expression, and the joins to write after this table
pub(super) fn unit_street_sql(a: &str) -> (String, String) {
    let lookups = format!("{}.property_registry_lookups_code", get_pr_schema());
    (
        format!(
            "trim(replace(replace(concat_ws(' ', street_generic.descriptio, street_link.descriptio, \
             {a}.address_street_name, street_orientation.descriptio), '’', ''''), ''' ', ''''))"
        ),
        format!(
            "LEFT JOIN {lookups}_generique_adresse street_generic ON street_generic.code = {a}.code_generique_adresse \
             LEFT JOIN {lookups}_lien_adresse street_link ON street_link.code = {a}.code_lien_adresse \
             LEFT JOIN {lookups}_orientation_adresse street_orientation \
                 ON street_orientation.code = {a}.code_orientation_adresse"
        ),
    )
}

/// SQL of a civic letter of the property registry as a suffix, ex: `A` for `-a`, empty for a unit or without letter
fn suffix_sql(letter: &str) -> String {
    format!(
        "CASE WHEN {letter} ~ '[^-0-9 ]' THEN upper(regexp_replace({letter}, '[- ]', '', 'g')) ELSE '' END"
    )
}

/// SQL of the civic number of a RQA address, null without number
///
/// * `a` - Alias of the addresses
pub(super) fn rqa_civic_sql(a: &str) -> String {
    civic_sql(
        &format!("{a}.numero_municipal"),
        &format!("{a}.numero_municipal_suffixe"),
    )
}

/// SQL of the civic number of an OSM address having a single one, ex: `12A` for `12 a`
///
/// * `o` - Alias of the addresses
pub(super) fn osm_civic_sql(o: &str) -> String {
    format!("upper(regexp_replace({o}.housenumber, '[- ]', '', 'g'))")
}

/// SQL of a civic number with its suffix, null without number. A suffix which is not letters stays apart: `12 1/2`
/// and `12 1` are neither 121/2 nor 121.
///
/// * `number`, `suffix` - Columns
pub(super) fn civic_sql(number: &str, suffix: &str) -> String {
    format!(
        "{number} || CASE WHEN {suffix} ~ '^ *[A-Za-z]' THEN upper(replace({suffix}, ' ', '')) \
         ELSE COALESCE(' ' || NULLIF(trim({suffix}), ''), '') END"
    )
}
