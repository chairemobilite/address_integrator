use dotenv::from_path;
use indexmap::IndexMap;
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;
use std::sync::Once;

static INIT: Once = Once::new();

/// Configuration for database connections and other settings
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub test_database_url: Option<String>,
}

// Pre-compile regexes for saint/sainte abbreviations (also inside discriminators, ex: "(Ste-Geneviève)")
static SAINT_REGEXES: Lazy<[Regex; 12]> = Lazy::new(|| {
    [
        Regex::new(r"(^|\s|-|\()St-").unwrap(),
        Regex::new(r"(^|\s|-|\()Ste-").unwrap(),
        Regex::new(r"(^|\s|-|\()St\.\s*").unwrap(),
        Regex::new(r"(^|\s|-|\()Ste\.\s*").unwrap(),
        Regex::new(r"(^|\s|-|\()ST-").unwrap(),
        Regex::new(r"(^|\s|-|\()STE-").unwrap(),
        Regex::new(r"(^|\s|-|\()ST\.\s*").unwrap(),
        Regex::new(r"(^|\s|-|\()STE\.\s*").unwrap(),
        Regex::new(r"(^|\s|-|\()st-").unwrap(),
        Regex::new(r"(^|\s|-|\()ste-").unwrap(),
        Regex::new(r"(^|\s|-|\()st\.\s*").unwrap(),
        Regex::new(r"(^|\s|-|\()ste\.\s*").unwrap(),
    ]
});

// Pre-compile regexes for number suffixes
static NUMBER_SUFFIX_REGEX_MAP: Lazy<HashMap<&'static str, Regex>> = Lazy::new(|| {
    let mut map = HashMap::new();
    for (original, _replacement) in REPLACE_NUMBER_SUFFIXES_MAP.iter() {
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
    for (original, _replacement) in REPLACE_ORIENTATIONS_MAP.iter() {
        let pattern = format!(r"(?i)(\s){}$", regex::escape(original));
        if let Ok(regex) = Regex::new(&pattern) {
            map.insert(*original, regex);
        }
    }
    map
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
                "Avenue",
                "Boulevard",
                "Circle",
                "Crescent",
                "Concession",
                "Drive",
                "Garden",
                "Court",
                "Crescent",
                "Lane",
                "Place",
                "Road",
                "Ridge",
                "Route",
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
        ("avenue", "Avenue"),
        ("boulevard", "Boulevard"),
        ("circle", "Circle"),
        ("crescent", "Crescent"),
        ("croissant", "Croissant"),
        ("concession", "Concession"),
        ("drive", "Drive"),
        ("garden", "Garden"),
        ("court", "Court"),
        ("lane", "Lane"),
        ("place", "Place"),
        ("rang", "Rang"),
        ("road", "Road"),
        ("ridge", "Ridge"),
        ("route", "Route"),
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
    determinants.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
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

/// Canada Post abbreviations for street generics and places (based on official guidelines)
/// Reference: https://www.canadapost-postescanada.ca/scp/fr/soutien/sujet/directives-adressage/symboles-et-abreviations.page
pub static CANADA_POST_STREET_GENERIC_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        // French generics
        ("Allée", "Allée"),
        ("Avenue", "Av"),      // French Avenue uses Av
        ("Boulevard", "Boul"), // French Boulevard uses Boul
        ("Carré", "Car"),
        ("Carrefour", "Carref"),
        ("Centre", "C"), // French Centre uses C
        ("Cercle", "Cercle"),
        ("Chemin", "Ch"),
        ("Côte", "Côte"),
        ("Cour", "Cour"),
        ("Croissant", "Crois"),
        ("Cul-de-sac", "Cds"),
        ("Échangeur", "Éch"),
        ("Esplanade", "Espl"),
        ("Impasse", "Imp"),
        ("Île", "Île"),
        ("Montée", "Montée"),
        ("Parc", "Parc"),
        ("Passage", "Pass"),
        ("Place", "Place"),
        ("Plateau", "Plat"),
        ("Pointe", "Pointe"),
        ("Promenade", "Prom"),
        ("Quai", "Quai"),
        ("Rang", "Rang"),
        ("Route", "Rte"),
        ("Rue", "Rue"),
        ("Ruelle", "Rle"),
        ("Rond-point", "Rdpt"),
        ("Sentier", "Sent"),
        ("Terrasse", "Tsse"),
        ("Voie", "Voie"),
        // English generics (where different from French)
        // Note: In Quebec, we prioritize French abbreviations, so:
        // - "Boulevard" uses French "boul" instead of English "Blvd"
        // - "Avenue" uses French "Av" instead of English "Ave"
        // - "Centre" uses English "Ctr" instead of French "C"
        /*
        ("Avenue", "Ave"),
        ("Boulevard", "blvd"),
        ("Bay", "Bay"),
        ("Beach", "Beach"),
        ("Bend", "Bend"),
        ("By-pass", "Bypass"),
        ("Byway", "Byway"),
        ("Campus", "Campus"),
        ("Cape", "Cape"),
        ("Centre", "Ctr"),
        ("Chase", "Chase"),
        ("Circle", "Cir"),
        ("Circuit", "Cirt"),
        ("Close", "Close"),
        ("Common", "Common"),
        ("Concession", "Conc"),
        ("Corners", "Crnrs"),
        ("Court", "Court"),
        ("Crossing", "Cross"),
        ("Dale", "Dale"),
        ("Dell", "Dell"),
        ("Diversion", "Divers"),
        ("Downs", "Downs"),
        ("Drive", "Dr"),
        ("End", "End"),
        ("Estates", "Estate"),
        ("Expressway", "Expy"),
        ("Extension", "Exten"),
        ("Farm", "Farm"),
        ("Field", "Field"),
        ("Forest", "Forest"),
        ("Freeway", "Fwy"),
        ("Front", "Front"),
        ("Gardens", "Gdns"),
        ("Gate", "Gate"),
        ("Glade", "Glade"),
        ("Glen", "Glen"),
        ("Green", "Green"),
        ("Grounds", "Gdns"),
        ("Grove", "Grove"),
        ("Harbour", "Harbr"),
        ("Heath", "Heath"),
        ("Heights", "Hts"),
        ("Highlands", "Hghlds"),
        ("Highway", "Hwy"),
        ("Hill", "Hill"),
        ("Hollow", "Hollow"),
        ("Inlet", "Inlet"),
        ("Island", "Island"),
        ("Key", "Key"),
        ("Knoll", "Knoll"),
        ("Landing", "Landing"),
        ("Lane", "Lane"),
        ("Limits", "Lmts"),
        ("Line", "Line"),
        ("Link", "Link"),
        ("Lookout", "Lkout"),
        ("Loop", "Loop"),
        ("Mall", "Mall"),
        ("Manor", "Manor"),
        ("Maze", "Maze"),
        ("Meadow", "Meadow"),
        ("Mews", "Mews"),
        ("Moor", "Moor"),
        ("Mount", "Mount"),
        ("Mountain", "Mtn"),
        ("Orchard", "Orch"),
        ("Parade", "Parade"),
        ("Park", "Pk"),
        ("Parkway", "Pky"),
        ("Path", "Path"),
        ("Pathway", "Ptway"),
        ("Pines", "Pines"),
        ("Plaza", "Plaza"),
        ("Point", "Pt"),
        ("Port", "Port"),
        ("Private", "Pvt"),
        ("Quay", "Quay"),
        ("Ramp", "Ramp"),
        ("Range", "Rg"),
        ("Ridge", "Ridge"),
        ("Rise", "Rise"),
        ("Road", "Rd"),
        ("Row", "Row"),
        ("Run", "Run"),
        ("Square", "Sq"),
        ("Street", "St"),
        ("Subdivision", "Subdiv"),
        ("Terrace", "Terr"),
        ("Thicket", "Thick"),
        ("Towers", "Towers"),
        ("Townline", "Tline"),
        ("Trail", "Trail"),
        ("Turnabout", "Trnabt"),
        ("Vale", "Vale"),
        ("Via", "Via"),
        ("View", "View"),
        ("Village", "Villge"),
        ("Villas", "Villas"),
        ("Vista", "Vista"),
        ("Walk", "Walk"),
        ("Way", "Way"),
        ("Wharf", "Wharf"),
        ("Wood", "Wood"),
        ("Wynd", "Wynd"),*/
    ])
});

/// Reverse map for expanding Canada Post street generic abbreviations back to full forms
/// This is used to expand abbreviations like "Ch" back to "Chemin" for comparison
pub static CANADA_POST_STREET_GENERIC_EXPANSIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        // French generics (reverse of CANADA_POST_STREET_GENERIC_ABBREVIATIONS)
        ("Allée", "Allée"),
        ("Av", "Avenue"),
        ("Boul", "Boulevard"),
        ("Car", "Carré"),
        ("Carref", "Carrefour"),
        ("C", "Centre"),
        ("Cercle", "Cercle"),
        ("Ch", "Chemin"),
        ("Côte", "Côte"),
        ("Cour", "Cour"),
        ("Crois", "Croissant"),
        ("Cds", "Cul-de-sac"),
        ("Éch", "Échangeur"),
        ("Espl", "Esplanade"),
        ("Imp", "Impasse"),
        ("Île", "Île"),
        ("Montée", "Montée"),
        ("Parc", "Parc"),
        ("Pass", "Passage"),
        ("Place", "Place"),
        ("Plat", "Plateau"),
        ("Pointe", "Pointe"),
        ("Prom", "Promenade"),
        ("Quai", "Quai"),
        ("Rang", "Rang"),
        ("Rte", "Route"),
        ("Rue", "Rue"),
        ("Rle", "Ruelle"),
        ("Rdpt", "Rond-point"),
        ("Sent", "Sentier"),
        ("Tsse", "Terrasse"),
        ("Voie", "Voie"),
    ])
});

/// Canada Post abbreviations for orientations (cardinal directions)
/// Reference: https://www.canadapost-postescanada.ca/scp/fr/soutien/sujet/directives-adressage/symboles-et-abreviations.page
pub static CANADA_POST_ORIENTATION_ABBREVIATIONS: Lazy<HashMap<&str, &str>> = Lazy::new(|| {
    HashMap::from([
        // French
        ("Est", "E"),
        ("Nord", "N"),
        ("Nord-Est", "NE"),
        ("Nord-Ouest", "NO"),
        ("Sud", "S"),
        ("Sud-Est", "SE"),
        ("Sud-Ouest", "SO"),
        ("Ouest", "O"),
        // English
        ("East", "E"),
        ("North", "N"),
        ("Northeast", "NE"),
        ("Northwest", "NW"),
        ("South", "S"),
        ("Southeast", "SE"),
        ("Southwest", "SW"),
        ("West", "W"),
    ])
});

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

/// Loads configuration from ../.env into environment variables
/// This is called automatically when using get_env_value()
pub fn init() {
    INIT.call_once(|| {
        // Load from ../.env file
        let env_path = get_env_path();
        if let Err(e) = from_path(&env_path) {
            eprintln!(
                "Warning: Failed to load .env file from {:?}: {}",
                env_path, e
            );
        }
    });

    // This function can be used to initialize any global configuration
    // For now, it just ensures the lazy static is initialized
    Lazy::force(&LATIN_TO_ASCII_MAP);
}

/// Gets the path to the .env file
fn get_env_path() -> PathBuf {
    // For tests - use ENV_PATH if provided
    if let Ok(test_path) = env::var("ENV_PATH") {
        return PathBuf::from(test_path);
    }

    // Walk up the directory tree to find the .env file or workspace root
    match env::current_dir() {
        Ok(mut dir) => {
            // Look for .env file in current directory and parent directories
            loop {
                let env_path = dir.join(".env");

                if env_path.exists() {
                    return env_path;
                }

                // Also check for workspace indicators (package.json, Cargo.toml at root)
                let workspace_indicators = [dir.join("package.json"), dir.join("Cargo.toml")];

                for indicator in &workspace_indicators {
                    if indicator.exists() {
                        let potential_env = dir.join(".env");
                        if potential_env.exists() {
                            return potential_env;
                        }
                    }
                }

                // Try to go up one level
                match dir.parent() {
                    Some(parent) => {
                        dir = parent.to_path_buf();
                    }
                    None => {
                        break;
                    }
                }
            }

            // Fallback: try the original logic
            let original_current_dir = env::current_dir().unwrap();
            let parent_dir = original_current_dir
                .parent()
                .unwrap_or(&original_current_dir);
            parent_dir.join(".env")
        }
        Err(_) => PathBuf::from("../.env"),
    }
}

/// Gets a value from environment variables with a default fallback
/// Initializes config if not already done
/// Automatically handles test mode: if TEST_MODE=true, tries TEST_<key> first, then <key>, then default
pub fn get_env_value(key: &str, default: &str) -> String {
    // Initialize config if not already done
    init();

    // Check if we're in test mode (avoid recursion by checking directly)
    let test_mode = match env::var("TEST_MODE") {
        Ok(value) => value.to_lowercase() == "true",
        Err(_) => false,
    };

    if test_mode {
        // Try TEST_<key> first
        let test_key = format!("TEST_{}", key);
        match env::var(&test_key) {
            Ok(value) => return value,
            Err(_) => {
                // Fall back to regular key
                match env::var(key) {
                    Ok(value) => return value,
                    Err(_) => return default.to_string(),
                }
            }
        }
    } else {
        // Normal mode - use regular key
        match env::var(key) {
            Ok(value) => value,
            Err(_) => default.to_string(),
        }
    }
}

/// Checks if the application is running in test mode
/// Returns true if TEST_MODE environment variable is set to "true"
pub fn is_test_mode() -> bool {
    // Initialize config if not already done
    init();

    // Check directly to avoid recursion with get_env_value
    match env::var("TEST_MODE") {
        Ok(value) => value.to_lowercase() == "true",
        Err(_) => false,
    }
}

impl Config {
    pub fn from_env() -> Self {
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgresql://localhost/address_integrator".to_string());

        let test_database_url = env::var("TEST_DATABASE_URL").ok();

        Config {
            database_url,
            test_database_url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Environment variables are global to the process and tests run in parallel, so the tests
    /// changing them must hold this lock
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_env() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn test_get_env_value() {
        let _env = lock_env();
        // Backup existing value
        let original_value = env::var("TEST_CONFIG_KEY").ok();

        // Set a value
        env::set_var("TEST_CONFIG_KEY", "test_value");

        // Test getting value
        assert_eq!(get_env_value("TEST_CONFIG_KEY", "default"), "test_value");

        // Test getting default value for missing key
        assert_eq!(get_env_value("MISSING_KEY", "default"), "default");

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_CONFIG_KEY", val),
            None => env::remove_var("TEST_CONFIG_KEY"),
        }
    }

    #[test]
    fn test_env_file_loading() {
        let _env = lock_env();
        // Generate a unique test ID
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let test_id = format!("{}_{}", timestamp, counter);

        // Create a temporary .env file
        let test_env_name = format!(".env.test_{}", test_id);
        let env_file_path = std::path::Path::new(&test_env_name);

        // Create test env content
        let env_content = "TEST_ENV_KEY=env_value\n";

        // Write content to file
        fs::write(env_file_path, env_content).unwrap();

        // Backup existing value
        let original_value = env::var("TEST_ENV_KEY").ok();
        env::remove_var("TEST_ENV_KEY");

        // Set up test environment
        env::set_var("ENV_PATH", env_file_path.to_str().unwrap());

        // Load the env file directly for testing
        let _ = from_path(env_file_path);

        // Test the value
        assert_eq!(env::var("TEST_ENV_KEY").unwrap_or_default(), "env_value");

        // Clean up
        fs::remove_file(env_file_path).unwrap();
        env::remove_var("ENV_PATH");

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_ENV_KEY", val),
            None => env::remove_var("TEST_ENV_KEY"),
        }
    }

    #[test]
    fn test_environment_priority() {
        let _env = lock_env();
        // Generate a unique test ID
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let test_id = format!("{}_{}", timestamp, counter);

        // Create a temporary .env file
        let test_env_name = format!(".env.test_priority_{}", test_id);
        let env_file_path = std::path::Path::new(&test_env_name);

        // Create test env content
        let env_content = "TEST_PRIORITY_VAR=env_file_value\n";

        // Write content to file
        fs::write(env_file_path, env_content).unwrap();

        // Backup existing value
        let original_value = env::var("TEST_PRIORITY_VAR").ok();

        // Set environment variable directly (should take priority)
        env::set_var("TEST_PRIORITY_VAR", "env_value");

        // Load the env file directly for testing
        let _ = from_path(env_file_path);

        // Verify the environment variable value takes priority
        assert_eq!(env::var("TEST_PRIORITY_VAR").unwrap(), "env_value");

        // Clean up
        fs::remove_file(env_file_path).unwrap();

        // Restore original value
        match original_value {
            Some(val) => env::set_var("TEST_PRIORITY_VAR", val),
            None => env::remove_var("TEST_PRIORITY_VAR"),
        }
    }

    #[test]
    fn test_is_test_mode() {
        let _env = lock_env();
        // Backup existing values
        let original_value = env::var("TEST_MODE").ok();
        let original_env_path = env::var("ENV_PATH").ok();

        // Remove TEST_MODE first to ensure it's not set
        env::remove_var("TEST_MODE");

        // Remove ENV_PATH to prevent .env file from being loaded
        env::remove_var("ENV_PATH");

        // Force init() to run now (if it hasn't already) by calling it directly
        // This ensures that if init() hasn't been called yet, it won't find a .env file
        // because ENV_PATH is removed. If init() was already called, call_once() prevents
        // it from running again, so it won't reload the .env file.
        init();

        // Remove TEST_MODE again in case init() just loaded it from .env file
        // (This can happen if init() was called for the first time just above)
        env::remove_var("TEST_MODE");

        // Test default (false) - TEST_MODE not set
        // Since init() uses call_once(), it won't run again, so TEST_MODE stays removed
        assert_eq!(is_test_mode(), false);

        // Test true
        env::set_var("TEST_MODE", "true");
        assert_eq!(is_test_mode(), true);

        // Test TRUE (case insensitive)
        env::set_var("TEST_MODE", "TRUE");
        assert_eq!(is_test_mode(), true);

        // Test false
        env::set_var("TEST_MODE", "false");
        assert_eq!(is_test_mode(), false);

        // Test other values (should be false)
        env::set_var("TEST_MODE", "1");
        assert_eq!(is_test_mode(), false);

        // Restore original values
        match original_value {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
        match original_env_path {
            Some(val) => env::set_var("ENV_PATH", val),
            None => env::remove_var("ENV_PATH"),
        }
    }

    #[test]
    fn test_get_env_value_with_test_mode() {
        let _env = lock_env();
        // Use unique variable names to avoid conflicts with .env file
        let test_key = "TEST_CONFIG_UNIQUE_VAR";
        let regular_key = "CONFIG_UNIQUE_VAR";

        // Backup existing values
        let original_test_mode = env::var("TEST_MODE").ok();
        let original_regular = env::var(regular_key).ok();
        let original_test = env::var(test_key).ok();

        // Test normal mode (TEST_MODE not set)
        env::remove_var("TEST_MODE");
        env::set_var(regular_key, "production_value");
        env::set_var(test_key, "test_value");

        assert_eq!(get_env_value(regular_key, "default"), "production_value");

        // Test test mode - should prefer TEST_ prefix
        env::set_var("TEST_MODE", "true");
        assert_eq!(get_env_value(regular_key, "default"), "test_value");

        // Test test mode with no TEST_ prefix - should fall back to regular variable
        env::remove_var(test_key);
        assert_eq!(get_env_value(regular_key, "default"), "production_value");

        // Test test mode with neither variable - should use default
        env::remove_var(regular_key);
        assert_eq!(get_env_value(regular_key, "default"), "default");

        // Test normal mode with default
        env::set_var("TEST_MODE", "false");
        assert_eq!(get_env_value(regular_key, "default"), "default");

        // Restore original values
        match original_test_mode {
            Some(val) => env::set_var("TEST_MODE", val),
            None => env::remove_var("TEST_MODE"),
        }
        match original_regular {
            Some(val) => env::set_var(regular_key, val),
            None => env::remove_var(regular_key),
        }
        match original_test {
            Some(val) => env::set_var(test_key, val),
            None => env::remove_var(test_key),
        }
    }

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
