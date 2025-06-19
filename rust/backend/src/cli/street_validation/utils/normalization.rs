use shared::config::normalize_latin_text;

/// Normalize street name for comparison
pub fn normalize_street_name(name: &str) -> String {
    let mut result = normalize_latin_text(name)
        .replace("' ", "'")
        .to_lowercase()
        .trim()
        .to_string();
    result = result
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_street_name() {
        assert_eq!(normalize_street_name("Rue  de  la  Paix"), "rue de la paix");
        assert_eq!(
            normalize_street_name("  AVENUE PRINCIPALE  "),
            "avenue principale"
        );
        assert_eq!(
            normalize_street_name("Boulevard Saint-Laurent"),
            "boulevard saint-laurent"
        );
        assert_eq!(normalize_street_name("Rue des Érables"), "rue des erables");
        assert_eq!(
            normalize_street_name("Avenue du Château"),
            "avenue du chateau"
        );
        assert_eq!(
            normalize_street_name("Chemin de l'Église"),
            "chemin de l'eglise"
        );
        assert_eq!(
            normalize_street_name("Boulevard Côte-Vertu"),
            "boulevard cote-vertu"
        );
        assert_eq!(normalize_street_name("Rue François"), "rue francois");
        assert_eq!(normalize_street_name("Café"), "cafe");
        assert_eq!(normalize_street_name("Montréal"), "montreal");
        assert_eq!(normalize_street_name("Québec"), "quebec");
        assert_eq!(normalize_street_name("Rivière"), "riviere");
        assert_eq!(
            normalize_street_name("  RUE  DES  CÈDRES  "),
            "rue des cedres"
        );
        assert_eq!(
            normalize_street_name("AVENUE  CÔTE-D'OR"),
            "avenue cote-d'or"
        );
        assert_eq!(normalize_street_name("Rue Napoléon"), "rue napoleon");
        assert_eq!(normalize_street_name("Place Jérôme"), "place jerome");
    }
}
