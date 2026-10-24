#[derive(Debug, Default, PartialEq, Eq, Clone, serde::Serialize)]
pub struct ParsedStreet {
    pub municipality_code: i32,
    pub original: String,
    pub corrected: String, // remove abbreviations like "st/ste" -> "saint/e" and "ième" -> "e"
    pub normalized: String,
    pub generic: Option<String>,
    pub generic_normalized: Option<String>,
    pub specific: Option<String>,
    pub specific_normalized: Option<String>,
    pub determinant: Option<String>,
    pub determinant_normalized: Option<String>,
    pub orientation: Option<String>,
    pub orientation_normalized: Option<String>,
    pub discriminator: Option<String>,
    pub discriminator_normalized: Option<String>,
    pub number: Option<i32>,
    pub number_suffix: Option<String>,
}
