//! Types for the Référentiel québécois des adresses (RQA).
//!
//! The official product is a single address-centric flat file (GPKG/CSV). Street
//! names used for validation come from `odonyme_recompose_normal`, with components
//! already split by the MRNF (`generique_odonyme`, `particule_odonyme`, etc.).

/// Parse a 5-digit `code_municipalite` into the integer used by other sources.
pub fn parse_municipality_code(code: Option<&str>) -> Option<i32> {
    let trimmed = code?.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    trimmed.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_municipality_code_accepts_digits() {
        assert_eq!(parse_municipality_code(Some("19068")), Some(19068));
        assert_eq!(parse_municipality_code(Some("66023")), Some(66023));
        assert_eq!(parse_municipality_code(Some(" 23027 ")), Some(23027));
    }

    #[test]
    fn parse_municipality_code_rejects_empty_or_non_digits() {
        assert_eq!(parse_municipality_code(None), None);
        assert_eq!(parse_municipality_code(Some("")), None);
        assert_eq!(parse_municipality_code(Some("REQ03")), None);
    }
}
