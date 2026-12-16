//! Street name parts (generics, determinants, orientations, number suffixes) and text normalizations

use indexmap::IndexMap;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;

// Pre-compile regexes for saint/sainte abbreviations (also inside discriminators, ex: "(Ste-Geneviève)"): followed
// by a dash, or by a period with or without spaces or a dash after it (ex: "St.-Jean")
static SAINT_REGEXES: Lazy<[Regex; 12]> = Lazy::new(|| {
    [
        Regex::new(r"(^|\s|-|\()St-").unwrap(),
        Regex::new(r"(^|\s|-|\()Ste-").unwrap(),
        Regex::new(r"(^|\s|-|\()St\.[\s-]*").unwrap(),
        Regex::new(r"(^|\s|-|\()Ste\.[\s-]*").unwrap(),
        Regex::new(r"(^|\s|-|\()ST-").unwrap(),
        Regex::new(r"(^|\s|-|\()STE-").unwrap(),
        Regex::new(r"(^|\s|-|\()ST\.[\s-]*").unwrap(),
        Regex::new(r"(^|\s|-|\()STE\.[\s-]*").unwrap(),
        Regex::new(r"(^|\s|-|\()st-").unwrap(),
        Regex::new(r"(^|\s|-|\()ste-").unwrap(),
        Regex::new(r"(^|\s|-|\()st\.[\s-]*").unwrap(),
        Regex::new(r"(^|\s|-|\()ste\.[\s-]*").unwrap(),
    ]
});

// Pre-compile regexes for number suffixes
static NUMBER_SUFFIX_REGEX_MAP: Lazy<HashMap<&'static str, Regex>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for original in REPLACE_NUMBER_SUFFIXES_MAP.keys() {
        let pattern = format!(r"(?i)(\d+){}(\s|$)", regex::escape(original));
        if let Ok(regex) = Regex::new(&pattern) {
            map.insert(*original, regex);
        }
    }
    map
});

// Pre-compile regexes for orientation standardization
static ORIENTATION_REGEX_MAP: Lazy<HashMap<&'static str, Regex>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for original in REPLACE_ORIENTATIONS_MAP.keys() {
        let pattern = format!(r"(?i)(\s){}$", regex::escape(original));
        if let Ok(regex) = Regex::new(&pattern) {
            map.insert(*original, regex);
        }
    }
    map
});

/// Parts of the French words written with the ligature `œ`, in their `oe` form: cœur, sœur, chœur, mœurs, bœuf,
/// œuf, œil (œillet), œuvre (manœuvre), vœu, nœud. They are matched inside words too (Belœil, Jolicœur).
/// Taken from the official odonyms of Odonymie Québec, which write these words with `œ` and the foreign names
/// with `oe` (Joe, Glencoe, Goethe). French has `oe` without ligature too (moelle, coefficient): `oe` is not
/// replaced everywhere.
static LIGATURE_OE_WORD_PARTS: [&str; 10] = [
    "coeur", "soeur", "choeur", "moeur", "boeuf", "oeuf", "oeil", "oeuvr", "voeu", "noeud",
];

static LIGATURE_OE_REGEX: Lazy<Regex> = Lazy::new(|| {
    // ASCII case insensitive: the parts are ASCII, and the replacement keeps the byte positions
    Regex::new(&format!("(?i-u){}", LIGATURE_OE_WORD_PARTS.join("|"))).unwrap()
});

/// Latin character to ASCII mappings for street name normalization
/// This mapping handles French diacritics and other Latin characters commonly found in Quebec street names
pub static LATIN_TO_ASCII_MAP: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("à", "a"),
        ("á", "a"),
        ("â", "a"),
        ("ã", "a"),
        ("ä", "a"),
        ("å", "a"),
        ("è", "e"),
        ("é", "e"),
        ("ê", "e"),
        ("ë", "e"),
        ("ì", "i"),
        ("í", "i"),
        ("î", "i"),
        ("ï", "i"),
        ("ò", "o"),
        ("ó", "o"),
        ("ô", "o"),
        ("õ", "o"),
        ("ö", "o"),
        ("ù", "u"),
        ("ú", "u"),
        ("û", "u"),
        ("ü", "u"),
        ("À", "A"),
        ("Á", "A"),
        ("Â", "A"),
        ("Ã", "A"),
        ("Ä", "A"),
        ("Å", "A"),
        ("È", "E"),
        ("É", "E"),
        ("Ê", "E"),
        ("Ë", "E"),
        ("Ì", "I"),
        ("Í", "I"),
        ("Î", "I"),
        ("Ï", "I"),
        ("Ò", "O"),
        ("Ó", "O"),
        ("Ô", "O"),
        ("Õ", "O"),
        ("Ö", "O"),
        ("Ù", "U"),
        ("Ú", "U"),
        ("Û", "U"),
        ("Ü", "U"),
        ("ç", "c"),
        ("Ç", "C"),
        ("ñ", "n"),
        ("Ñ", "N"),
        ("ý", "y"),
        ("ÿ", "y"),
        ("Ý", "Y"),
        ("Ÿ", "Y"),
        ("æ", "ae"),
        ("Æ", "Ae"),
        ("œ", "oe"),
        ("Œ", "Oe"),
        ("’", "'"), // typographic apostrophe to ASCII apostrophe
    ])
});

pub static STREET_GENERICS_BY_LANGUAGE: Lazy<HashMap<&str, Vec<&str>>> = Lazy::new(|| {
    HashMap::from([
        (
            "fr",
            Vec::from([
                "Allée",
                "Autoroute",
                "Avenue",
                "Boulevard",
                "Carré",
                "Cercle",
                "Chemin",
                // English generic used as a French one, before the specific, on the street signs of some
                // municipalities, e.g. `Court Mackenzie` in Laval for the RQRR `MacKenzie Court`
                "Court",
                "Cours",
                "Croissant",
                "Côte",
                "Desserte",
                "Domaine",
                "Descente",
                "Échangeur",
                "Esplanade",
                "Impasse",
                "Jardin",
                "Montée",
                "Place",
                "Promenade",
                "Passage",
                "Rang",
                "Ruelle",
                "Route",
                "Rue",
                "Sentier",
                "Trait-carré",
                "Terrasse",
                "Traverse",
                "Voie",
            ]),
        ),
        (
            "en",
            Vec::from([
                "Alley",
                "Avenue",
                "Boulevard",
                "Circle",
                "Crescent",
                "Concession",
                "Drive",
                "Garden",
                "Court",
                "Highway",
                "Crescent",
                "Lane",
                "Place",
                "Road",
                "Ridge",
                "Route",
                "Row",
                "Square",
                "Street",
                "Terrace",
                "Trail",
            ]),
        ),
    ])
});

pub static STREET_GENERICS_PREFIXES_BY_NORMALIZED: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("allee", "Allée"),
        //("ancienne route", "Ancienne route"), -> we should use Route as Generic and Ancienne as specific
        ("autoroute", "Autoroute"),
        ("avenue", "Avenue"),
        ("boulevard", "Boulevard"),
        ("carre", "Carré"),
        ("cercle", "Cercle"),
        ("chemin", "Chemin"),
        // French use of the English generic, see `STREET_GENERICS_BY_LANGUAGE`
        ("court", "Court"),
        ("cours", "Cours"),
        ("croissant", "Croissant"),
        ("cote", "Côte"),
        ("desserte", "Desserte"),
        ("domaine", "Domaine"),
        ("descente", "Descente"),
        ("echangeur", "Échangeur"),
        ("esplanade", "Esplanade"),
        ("impasse", "Impasse"),
        ("jardin", "Jardin"),
        ("montee", "Montée"),
        ("place", "Place"),
        ("promenade", "Promenade"),
        ("passage", "Passage"),
        /* ("plateau", "Plateau"), -> not found in 2025 odonyms. Should it be as a prefix or suffix? */
        ("rang", "Rang"),
        ("ruelle", "Ruelle"),
        ("route", "Route"),
        ("rue", "Rue"),
        ("sentier", "Sentier"),
        ("trait-carre", "Trait-carré"),
        ("terrasse", "Terrasse"),
        ("traverse", "Traverse"),
        ("voie", "Voie"),
    ])
});

pub static STREET_GENERICS_SUFFIXES_BY_NORMALIZED: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("allee", "Allée"), // Grande Allée would return generic: Allée and specific: Grande
        ("alley", "Alley"),
        ("avenue", "Avenue"),
        ("boulevard", "Boulevard"),
        ("circle", "Circle"),
        ("crescent", "Crescent"),
        ("croissant", "Croissant"),
        ("concession", "Concession"),
        ("drive", "Drive"),
        ("garden", "Garden"),
        ("court", "Court"),
        ("highway", "Highway"),
        ("lane", "Lane"),
        ("place", "Place"),
        ("rang", "Rang"),
        ("road", "Road"),
        ("ridge", "Ridge"),
        ("route", "Route"),
        ("row", "Row"),
        ("rue", "Rue"),
        ("square", "Square"),
        ("street", "Street"),
        ("terrace", "Terrace"),
        ("trail", "Trail"),
        ("voie", "Voie"),
    ])
});

// Normally, this should be tested in non-normalized/lowercased street names,
// since De Maisonneuve (a person) should include the determinant "de" in the specific
// while Rue de Gaspé (where "de" is not part of the name of the city of Gaspé) should not.
pub static STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL: Lazy<IndexMap<&str, &str>> =
    Lazy::new(|| {
        let mut map = IndexMap::from([
            ("à", "a"),
            ("à l'", "a l'"),
            ("à la", "a la"),
            ("au", "au"),
            ("aux", "aux"),
            ("chez", "chez"),
            ("chez les", "chez les"),
            ("d'", "d'"),
            ("d'en", "d'en"),
            ("de", "de"),
            ("de l'", "de l'"),
            ("de la", "de la"),
            ("des", "des"),
            ("du", "du"),
            ("en", "en"),
            ("l'", "l'"),
            ("la", "la"),
            ("le", "le"),
            ("les", "les"),
            ("sur", "sur"),
            ("sur l'", "sur l'"),
            ("sur la", "sur la"),
            ("sur le", "sur le"),
            ("sur les", "sur les"),
        ]);
        map.sort_unstable_by(|k1, _, k2, _| k2.len().cmp(&k1.len()));
        map
    });

/// Sorted determinants by length (longest first) to ensure proper matching
pub static SORTED_STREET_DETERMINANTS: Lazy<Vec<(&'static str, &'static str)>> = Lazy::new(|| {
    let mut determinants: Vec<(&str, &str)> = STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL
        .iter()
        .map(|(&k, &v)| (k, v))
        .collect();

    // Sort by key length in descending order
    determinants.sort_by_key(|d| std::cmp::Reverse(d.0.len()));
    determinants
});

/// Abbreviated orientations (normalized) and their full French orientation
pub static FRENCH_ORIENTATION_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("n", "Nord"),
        ("s", "Sud"),
        ("e", "Est"),
        ("o", "Ouest"),
        ("w", "Ouest"), // Some streets use W for Ouest
        ("n-e", "Nord-Est"),
        ("ne", "Nord-Est"),
        ("n-o", "Nord-Ouest"),
        ("no", "Nord-Ouest"),
        ("nw", "Nord-Ouest"),
        ("s-e", "Sud-Est"),
        ("se", "Sud-Est"),
        ("s-o", "Sud-Ouest"),
        ("so", "Sud-Ouest"),
        ("sw", "Sud-Ouest"),
    ])
});

/// Abbreviated orientations (normalized) and their full English orientation
pub static ENGLISH_ORIENTATION_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("n", "North"),
        ("s", "South"),
        ("e", "East"),
        ("w", "West"),
        ("n-e", "Northeast"),
        ("ne", "Northeast"),
        ("n-w", "Northwest"),
        ("nw", "Northwest"),
        ("s-e", "Southeast"),
        ("se", "Southeast"),
        ("s-w", "Southwest"),
        ("sw", "Southwest"),
    ])
});

pub static REPLACE_ORIENTATIONS_MAP: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        ("northeast", "Northeast"),
        ("northwest", "Northwest"),
        ("southeast", "Southeast"),
        ("southwest", "Southwest"),
        ("north-east", "Northeast"),
        ("north-west", "Northwest"),
        ("south-east", "Southeast"),
        ("south-west", "Southwest"),
        ("nord-est", "Nord-Est"),
        ("nord-ouest", "Nord-Ouest"),
        ("sud-est", "Sud-Est"),
        ("sud-ouest", "Sud-Ouest"),
        ("nord", "Nord"),
        ("sud", "Sud"),
        ("est", "Est"),
        ("ouest", "Ouest"),
        ("north", "North"),
        ("south", "South"),
        ("east", "East"),
        ("west", "West"),
        // Abbreviated orientations depend on the language: see *_ORIENTATION_ABBREVIATIONS
    ])
});

pub static STREET_NUMBER_SUFFIXES: [&str; 7] = [
    "e", "er", "re", // French
    "th", "st", "nd", "rd", // English
];

pub static REPLACE_NUMBER_SUFFIXES_MAP: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        // French
        ("ème", "e"),
        ("eme", "e"),
        ("ième", "e"),
        ("ieme", "e"),
        ("ère", "re"),
        ("ere", "re"),
        ("ière", "re"),
        ("iere", "re"),
        ("ier", "er"),
        // English
        ("th", "th"), // keep to transform uppercase to lowercase
        ("st", "st"), // keep to transform uppercase to lowercase
        ("nd", "nd"), // keep to transform uppercase to lowercase
        ("rd", "rd"), // keep to transform uppercase to lowercase
        ("er", "er"), // keep to transform uppercase to lowercase
        ("re", "re"), // keep to transform uppercase to lowercase
        ("e", "e"),   // keep to transform uppercase to lowercase
    ])
});

/// Normalize text by converting all Latin characters to ASCII equivalents using replace-all approach
/// This handles multi-character inputs and outputs properly (e.g., 'æ' -> 'ae')
pub fn normalize_latin_text(text: &str) -> String {
    let mut result = text.to_string();

    // Apply all replacements from the map
    for (latin, ascii) in LATIN_TO_ASCII_MAP.iter() {
        result = result.replace(latin, ascii);
    }

    result
}

/// Write the ligature `œ` in the words that require it (see `LIGATURE_OE_WORD_PARTS`), keeping the case:
/// "Rue du Sacré-Coeur" -> "Rue du Sacré-Cœur", "RUE DU SACRE-COEUR" -> "RUE DU SACRE-CŒUR"
pub fn ligate_oe(text: &str) -> String {
    LIGATURE_OE_REGEX
        .replace_all(text, |caps: &regex::Captures| {
            let part = &caps[0];
            let index = part
                .to_ascii_lowercase()
                .find("oe")
                .expect("every part of LIGATURE_OE_WORD_PARTS has oe");
            let ligature = if part[index..].starts_with('O') {
                "Œ"
            } else {
                "œ"
            };
            format!("{}{ligature}{}", &part[..index], &part[index + 2..])
        })
        .to_string()
}

/// Unabbreviate saint/sainte in text
/// This replaces abbreviated forms like "St-" with their full forms like "Saint-"
/// using regex to ensure we only match at word boundaries or beginning of string
pub fn unabbreviate_saint(text: &str) -> String {
    // Apply replacements using pre-compiled regexes
    let mut result = text.to_string();

    // Replace mixed case variants (St-, Ste-)
    result = SAINT_REGEXES[0]
        .replace_all(&result, "${1}Saint-")
        .to_string();
    result = SAINT_REGEXES[1]
        .replace_all(&result, "${1}Sainte-")
        .to_string();
    result = SAINT_REGEXES[2]
        .replace_all(&result, "${1}Saint-")
        .to_string();
    result = SAINT_REGEXES[3]
        .replace_all(&result, "${1}Sainte-")
        .to_string();

    // Replace all-uppercase variants (ST-, STE-)
    result = SAINT_REGEXES[4]
        .replace_all(&result, "${1}Saint-")
        .to_string();
    result = SAINT_REGEXES[5]
        .replace_all(&result, "${1}Sainte-")
        .to_string();
    result = SAINT_REGEXES[6]
        .replace_all(&result, "${1}Saint-")
        .to_string();
    result = SAINT_REGEXES[7]
        .replace_all(&result, "${1}Sainte-")
        .to_string();

    // Replace lowercase variants (st-, ste-)
    result = SAINT_REGEXES[8]
        .replace_all(&result, "${1}saint-")
        .to_string();
    result = SAINT_REGEXES[9]
        .replace_all(&result, "${1}sainte-")
        .to_string();
    result = SAINT_REGEXES[10]
        .replace_all(&result, "${1}saint-")
        .to_string();
    result = SAINT_REGEXES[11]
        .replace_all(&result, "${1}sainte-")
        .to_string();

    result
}

/// Normalize number suffixes in text
/// This replaces longer forms like "ième" with their short forms like "e"
/// Only applies to suffixes preceded by a number and followed by a space or end of string
pub fn unabbreviate_number_suffixes(text: &str) -> String {
    let mut result = text.to_string();

    // Use pre-compiled regexes to find patterns like "123ième " or "123ième$" and replace only the suffix part
    for (original, regex) in NUMBER_SUFFIX_REGEX_MAP.iter() {
        let replacement = REPLACE_NUMBER_SUFFIXES_MAP.get(original).unwrap();
        result = regex
            .replace_all(&result, |caps: &regex::Captures| {
                format!("{}{}{}", &caps[1], replacement, &caps[2])
            })
            .to_string();
    }

    result
}

pub fn standardize_orientation(text: &str) -> String {
    let mut result = text.to_string();
    // Apply all replacements from the map using pre-compiled regexes
    for (original, regex) in ORIENTATION_REGEX_MAP.iter() {
        let replacement = REPLACE_ORIENTATIONS_MAP.get(original).unwrap();
        result = regex
            .replace_all(&result, |caps: &regex::Captures| {
                format!("{}{}", &caps[1], replacement)
            })
            .to_string();
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_latin_text() {
        assert_eq!(normalize_latin_text("éèêë"), "eeee");
        assert_eq!(normalize_latin_text("àáâäãå"), "aaaaaa");
        assert_eq!(normalize_latin_text("ìíîï"), "iiii");
        assert_eq!(normalize_latin_text("òóôöõ"), "ooooo");
        assert_eq!(normalize_latin_text("ùúûü"), "uuuu");
        assert_eq!(normalize_latin_text("ç"), "c");
        assert_eq!(normalize_latin_text("ñ"), "n");
        assert_eq!(normalize_latin_text("ÿ"), "y");
        assert_eq!(normalize_latin_text("ÉÈÊË"), "EEEE");
        assert_eq!(normalize_latin_text("ÀÁÂÄÃÅ"), "AAAAAA");
        assert_eq!(normalize_latin_text("ÌÍÎÏ"), "IIII");
        assert_eq!(normalize_latin_text("ÒÓÔÖÕ"), "OOOOO");
        assert_eq!(normalize_latin_text("ÙÚÛÜ"), "UUUU");
        assert_eq!(normalize_latin_text("Ç"), "C");
        assert_eq!(normalize_latin_text("Ñ"), "N");
        assert_eq!(normalize_latin_text("Ÿ"), "Y");
        assert_eq!(normalize_latin_text("Rue du Château"), "Rue du Chateau");
        assert_eq!(normalize_latin_text("Voilà"), "Voila");
    }

    #[test]
    fn test_ligate_oe() {
        let cases = [
            ("Rue du Sacré-Coeur", "Rue du Sacré-Cœur"),
            ("RUE DU SACRE-COEUR", "RUE DU SACRE-CŒUR"),
            ("Rue des Oeillets", "Rue des Œillets"),
            ("Rue des Soeurs", "Rue des Sœurs"),
            ("Chemin du Boeuf", "Chemin du Bœuf"),
            ("Rue de l'Oeuvre", "Rue de l'Œuvre"),
            ("Rue de la Manoeuvre", "Rue de la Manœuvre"),
            ("Rue du Voeu", "Rue du Vœu"),
            ("Rue du Noeud", "Rue du Nœud"),
            ("Rue du Choeur", "Rue du Chœur"),
            ("Rue Jolicoeur", "Rue Jolicœur"),
            ("Rue de Beloeil", "Rue de Belœil"),
            ("Rue Joe", "Rue Joe"),
            ("Rue Goethe", "Rue Goethe"),
            ("Rue du Groenland", "Rue du Groenland"),
            ("Rue Moeller", "Rue Moeller"),
            ("Rue de la Moelle", "Rue de la Moelle"),
            ("Rue du Sacré-Cœur", "Rue du Sacré-Cœur"),
        ];
        for (text, expected) in cases {
            assert_eq!(ligate_oe(text), expected, "{text}");
        }
    }

    #[test]
    fn test_unabbreviate_saint() {
        // Test with dash at beginning of string
        assert_eq!(unabbreviate_saint("St-Jean"), "Saint-Jean");
        assert_eq!(unabbreviate_saint("Ste-Marie"), "Sainte-Marie");

        // Test with dash after space
        assert_eq!(unabbreviate_saint(" St-Jean"), " Saint-Jean");
        assert_eq!(unabbreviate_saint(" Ste-Marie"), " Sainte-Marie");

        // Test with dash after dash
        assert_eq!(unabbreviate_saint("Gilles-St-Jean"), "Gilles-Saint-Jean");
        assert_eq!(
            unabbreviate_saint("Gilles-Ste-Marie"),
            "Gilles-Sainte-Marie"
        );

        // Test with period
        assert_eq!(unabbreviate_saint("St.Jean"), "Saint-Jean");
        assert_eq!(unabbreviate_saint("Ste.Marie"), "Sainte-Marie");
        assert_eq!(unabbreviate_saint("Rue St.-Jean"), "Rue Saint-Jean");
        assert_eq!(unabbreviate_saint("Rue STE. -Marie"), "Rue Sainte-Marie");
        assert_eq!(unabbreviate_saint("rue st.-jean"), "rue saint-jean");
        assert_eq!(unabbreviate_saint(" St.Jean"), " Saint-Jean");
        assert_eq!(unabbreviate_saint(" Ste.Marie"), " Sainte-Marie");
        assert_eq!(unabbreviate_saint("Gilles-St.Jean"), "Gilles-Saint-Jean");
        assert_eq!(
            unabbreviate_saint("Gilles-Ste.Marie"),
            "Gilles-Sainte-Marie"
        );

        // Test that it doesn't match when part of a word
        assert_eq!(unabbreviate_saint("Abbst-Jean"), "Abbst-Jean");
        assert_eq!(unabbreviate_saint("Abbste-Marie"), "Abbste-Marie");
        assert_eq!(unabbreviate_saint("AbbSt-Jean"), "AbbSt-Jean");
        assert_eq!(unabbreviate_saint("AbbSte-Marie"), "AbbSte-Marie");

        // Test with spaces
        assert_eq!(unabbreviate_saint("Rue St-Jean"), "Rue Saint-Jean");
        assert_eq!(
            unabbreviate_saint("Boulevard Ste-Marie"),
            "Boulevard Sainte-Marie"
        );

        // Test mixed case
        assert_eq!(unabbreviate_saint(" st-Jean"), " saint-Jean");
        assert_eq!(unabbreviate_saint(" Ste-MARIE"), " Sainte-MARIE");
        assert_eq!(unabbreviate_saint(" gilles-st-jean"), " gilles-saint-jean");
        assert_eq!(
            unabbreviate_saint(" gilles-ste-marie"),
            " gilles-sainte-marie"
        );

        // Test that it doesn't change non-abbreviated forms
        assert_eq!(unabbreviate_saint(" Saint-Laurent"), " Saint-Laurent");
        assert_eq!(unabbreviate_saint(" Sainte-Foy"), " Sainte-Foy");
        assert_eq!(unabbreviate_saint("Saint-Laurent"), "Saint-Laurent");
        assert_eq!(unabbreviate_saint("Sainte-Foy"), "Sainte-Foy");

        // Test that it doesn't change "st" without dash or period
        assert_eq!(unabbreviate_saint("Rue st jean"), "Rue st jean");

        // Test all-uppercase variants (common in Property Registry data)
        assert_eq!(unabbreviate_saint("ST-PIERRE"), "Saint-PIERRE");
        assert_eq!(unabbreviate_saint("STE-MARIE"), "Sainte-MARIE");
        assert_eq!(
            unabbreviate_saint("Chemin des ST-PIERRE"),
            "Chemin des Saint-PIERRE"
        );
        assert_eq!(
            unabbreviate_saint("Chemin des STE-MARIE"),
            "Chemin des Sainte-MARIE"
        );
        assert_eq!(unabbreviate_saint("ST.PIERRE"), "Saint-PIERRE");
        assert_eq!(unabbreviate_saint("STE.MARIE"), "Sainte-MARIE");
        assert_eq!(
            unabbreviate_saint(" Chemin des ST-PIERRE"),
            " Chemin des Saint-PIERRE"
        );
        assert_eq!(
            unabbreviate_saint("Gilles-ST-PIERRE"),
            "Gilles-Saint-PIERRE"
        );
    }

    #[test]
    fn test_unabbreviate_number_suffixes() {
        assert_eq!(unabbreviate_number_suffixes("Avenue 1ère"), "Avenue 1re");
        assert_eq!(unabbreviate_number_suffixes("123ième "), "123e ");
        assert_eq!(unabbreviate_number_suffixes("123ième"), "123e");
        assert_eq!(unabbreviate_number_suffixes("123ère "), "123re ");
        assert_eq!(unabbreviate_number_suffixes("123ère"), "123re");
        assert_eq!(unabbreviate_number_suffixes("123ieme "), "123e ");
        assert_eq!(unabbreviate_number_suffixes("123ieme"), "123e");
        assert_eq!(unabbreviate_number_suffixes("123ème "), "123e ");
        assert_eq!(unabbreviate_number_suffixes("123ème"), "123e");
        assert_eq!(unabbreviate_number_suffixes("123eme "), "123e ");
        assert_eq!(unabbreviate_number_suffixes("123eme"), "123e");
        assert_eq!(unabbreviate_number_suffixes("123ière "), "123re ");
        assert_eq!(unabbreviate_number_suffixes("123ière"), "123re");
        assert_eq!(unabbreviate_number_suffixes("123iere "), "123re ");
        assert_eq!(unabbreviate_number_suffixes("123iere"), "123re");
        assert_eq!(unabbreviate_number_suffixes("123ier "), "123er ");
        assert_eq!(unabbreviate_number_suffixes("123ier"), "123er");
    }
}
