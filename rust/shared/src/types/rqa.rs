//! Types for the Référentiel québécois des adresses (RQA).
//!
//! The official product is a single address-centric flat file (GPKG/CSV). Street
//! names used for validation come from `odonyme_recompose_normal`, with components
//! already split by the MRNF (`generique_odonyme`, `particule_odonyme`, etc.).

use serde::{Deserialize, Serialize};
use serde_with::{serde_as, skip_serializing_none};

/// One RQA address row after import (no geometry — use lat/lon or query `geog`).
#[serde_as]
#[skip_serializing_none]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RqaAddressRecord {
    pub identifiant_unique_adresse: String,
    pub numero_municipal: Option<i32>,
    pub numero_municipal_suffixe: Option<String>,
    pub numero_unite: Option<String>,
    pub type_unite: Option<String>,
    pub code_postal: Option<String>,
    pub seqodo: Option<i32>,
    pub generique_odonyme: Option<String>,
    pub particule_odonyme: Option<String>,
    pub specifique_odonyme: Option<String>,
    pub point_cardinal_odonyme: Option<String>,
    pub odonyme_recompose_normal: Option<String>,
    pub discriminant_odonyme: Option<String>,
    pub adresse_formatee: Option<String>,
    pub etat: Option<String>,
    pub code_municipalite: Option<String>,
    pub municipality_code: Option<i32>,
    pub nom_municipalite: Option<String>,
    pub longitude: Option<f64>,
    pub latitude: Option<f64>,
}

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
