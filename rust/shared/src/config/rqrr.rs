//! RQRR road segments that are not streets

/// Lowercase RQRR odonyms that are only a placeholder for an unnamed road (private road, highway
/// interchange ramp, etc.). A segment with a placeholder on both sides is not a street: it stays in the
/// RQRR table but is excluded from the map and from the analyses. Names containing one of them
/// ("Voie Camillien-Houde") are real names. The rare "Chemin Privé", "Rue Privée", "Allée Sans nom",
/// "Rue Sans Nom" and "Ruelle Sans-nom" (2 to 39 segments each in RQRR 2026) may be real names: they
/// are checked case by case.
pub static RQRR_UNNAMED_ODONYMS: [&str; 1] = [
    "voie", // RQRR 2026: 17 773 segments, in 625 municipalities
];

/// RQRR `classification_routiere` values of segments that are not streets (ferry links): like the
/// unnamed segments, they stay in the RQRR table but are excluded from the map and from the analyses
pub static RQRR_EXCLUDED_CLASSIFICATIONS: [&str; 1] = [
    "Liaison maritime", // RQRR 2026: 99 segments
];

/// RQRR `caracteristique_route` of the segments without a road: points of about 5 m anchoring the
/// addresses of a place (an island, a lake, a club...) or of a street without a road. A side whose name
/// has no street generic names a place, which is compared with the OSM places instead of the OSM streets.
pub static RQRR_VIRTUAL_CHARACTERISTIC: &str = "Virtuel"; // RQRR 2026: 1 742 segments, in 313 municipalities
