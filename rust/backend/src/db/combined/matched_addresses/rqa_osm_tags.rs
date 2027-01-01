//! OSM tags of single RQA addresses, for an editor adding them to OSM one at a time

use super::*;

/// RQA address to add to OSM
#[derive(Clone, Debug)]
pub(in crate::db::combined) struct RqaAddress<'a> {
    /// Civic number with its suffix, ex: `12A`
    pub civic: Option<&'a str>,
    /// Corrected name of its combined street, with its discriminator
    pub street: Option<&'a str>,
    /// Its postal codes, with a space
    pub postal_codes: &'a [String],
    /// Whether it has none in OSM, decided by hand (see `AddressAction::NoPostalCode`)
    pub has_no_postal_code: bool,
    /// (longitude, latitude)
    pub point: (f64, f64),
}

/// Names which can be the city, the suburb and the borough of the addresses of a municipality
#[derive(Default)]
struct PlaceNames {
    municipality: String,
    /// Canada Post municipality names, see `postal_city_names`
    postal: HashMap<String, Vec<String>>,
    /// By point, see `former_municipalities_and_boroughs`
    former_municipalities: HashMap<(u64, u64), String>,
    boroughs: HashMap<(u64, u64), String>,
}

impl PlaceNames {
    /// Tags of an address, the ones of the combined addresses (see `osm_tags`). None when the address would not be
    /// whole in OSM, as in the UI: without combined street, letter or no suffix after its civic number or single postal
    /// code, unless it is decided that it has none, or with a city to choose by hand (see `is_city_to_choose`).
    fn osm_tags(&self, address: &RqaAddress) -> Option<Value> {
        let civic = address.civic?;
        let suffix = civic.trim_start_matches(|c: char| c.is_ascii_digit());
        let postal_code = match address.postal_codes {
            _ if address.has_no_postal_code => None,
            [postal_code] => Some(postal_code),
            _ => return None,
        };
        if !suffix.chars().all(char::is_alphabetic) {
            return None;
        }
        let postal_names = address_postal_names(address.postal_codes, &self.postal);
        let suburb = self.former_municipalities.get(&point_key(address.point));
        let borough = self.boroughs.get(&point_key(address.point));
        // In a part of a municipality, its name is the city, as in `matched_features`
        let city = if suburb.is_some() || borough.is_some() {
            Some(self.municipality.clone())
        } else if is_city_to_choose(address.street, &postal_names) {
            return None;
        } else {
            (osm_cities(address.street, &self.municipality, &postal_names).into_iter()).next()
        };
        osm_tags::osm_tags(&json!({
            "combinee": true,
            "numero": civic[..civic.len() - suffix.len()].parse::<i64>().ok()?,
            "suffixe": suffix,
            "rue": address.street,
            "code_postal": postal_code,
            "ville": city,
            "ancienne_municipalite": suburb,
            "arrondissement": borough,
        }))
    }
}

/// OSM tags of RQA addresses of the municipality `code`, in the same order, None for those not to add as they are (see
/// `PlaceNames::osm_tags`)
pub(in crate::db::combined) async fn rqa_osm_tags(
    code: i32,
    addresses: &[RqaAddress<'_>],
) -> Result<Vec<Option<Value>>> {
    let combined = Vec::from_iter(addresses.iter().filter(|address| address.street.is_some()));
    if combined.is_empty() {
        return Ok(vec![None; addresses.len()]);
    }
    let postal_codes: HashSet<&String> = combined.iter().flat_map(|a| a.postal_codes).collect();
    let postal_codes = Vec::from_iter(postal_codes);
    let (municipality, postal, [former_municipalities, boroughs]) = tokio::try_join!(
        get_municipality_by_code(code),
        postal_city_names(&postal_codes),
        former_municipalities_and_boroughs(code, combined.iter().map(|address| address.point)),
    )?;
    let names = PlaceNames {
        municipality: municipality.map(|m| m.name).unwrap_or_default(),
        postal,
        former_municipalities,
        boroughs,
    };
    Ok(addresses.iter().map(|a| names.osm_tags(a)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINT: (f64, f64) = (-61.5, 47.5);

    /// Municipality whose postal code `G4T 6A6` has a Canada Post name, and `G4T 6A7` several
    fn names() -> PlaceNames {
        let postal = [
            ("G4T 6A6", vec!["Grosse-Île"]),
            ("G4T 6A7", vec!["Fatima", "Grosse-Île"]),
        ];
        PlaceNames {
            municipality: "Les Îles".to_string(),
            postal: (postal.into_iter())
                .map(|(code, names)| {
                    (
                        code.to_string(),
                        names.into_iter().map(str::to_string).collect(),
                    )
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn test_osm_tags() {
        let in_part = || HashMap::from([(point_key(POINT), "Partie".to_string())]);
        // (description, civic number, street, postal codes, names, tags after the housenumber and the street)
        let cases = [
            (
                "Canada Post name",
                ("12", "Rue A", vec!["G4T 6A6"], names()),
                Some(
                    json!({ "addr:housenumber": "12", "addr:street": "Rue A", "addr:city": "Grosse-Île" }),
                ),
            ),
            (
                "several Canada Post names, letter suffix",
                ("12A", "Rue A", vec!["G4T 6A7"], names()),
                Some(
                    json!({ "addr:housenumber": "12A", "addr:street": "Rue A", "addr:city": "Les Îles" }),
                ),
            ),
            (
                "discriminator",
                ("12", "Rue A (Fatima)", vec!["G4T 6A7"], names()),
                Some(
                    json!({ "addr:housenumber": "12", "addr:street": "Rue A", "addr:city": "Fatima" }),
                ),
            ),
            (
                "former municipality",
                (
                    "12",
                    "Rue A (Fatima)",
                    vec!["G4T 6A6"],
                    PlaceNames {
                        former_municipalities: in_part(),
                        ..names()
                    },
                ),
                Some(json!({
                    "addr:housenumber": "12", "addr:street": "Rue A", "addr:city": "Les Îles", "addr:suburb": "Partie"
                })),
            ),
            (
                "borough",
                (
                    "12",
                    "Rue A",
                    vec!["G4T 6A6"],
                    PlaceNames {
                        boroughs: in_part(),
                        ..names()
                    },
                ),
                Some(json!({
                    "addr:housenumber": "12", "addr:street": "Rue A", "addr:city": "Les Îles", "addr:borough": "Partie"
                })),
            ),
            (
                "city to choose",
                ("12", "Rue A (Fatima)", vec!["G4T 6A6"], names()),
                None,
            ),
            (
                "number suffix",
                ("12 1", "Rue A", vec!["G4T 6A6"], names()),
                None,
            ),
            ("no postal code", ("12", "Rue A", vec![], names()), None),
            (
                "several postal codes",
                ("12", "Rue A", vec!["G4T 6A6", "G4T 6A7"], names()),
                None,
            ),
        ];
        for (description, (civic, street, codes, names), expected) in cases {
            let postal_codes: Vec<String> = codes.iter().map(|code| code.to_string()).collect();
            let expected = expected.map(|mut tags| {
                tags["addr:postcode"] = json!(codes[0]);
                tags
            });
            let address = RqaAddress {
                civic: Some(civic),
                street: Some(street),
                postal_codes: &postal_codes,
                has_no_postal_code: false,
                point: POINT,
            };
            assert_eq!(names.osm_tags(&address), expected, "{description}");
        }
    }

    #[test]
    fn test_osm_tags_decided_without_postal_code() {
        // (postal codes of the RQA, `addr:city`)
        let cases = [
            (vec![], "Les Îles"),
            (vec!["G4T 6A6"], "Grosse-Île"),
            (vec!["G4T 6A6", "G4T 6A7"], "Les Îles"),
        ];
        for (codes, city) in cases {
            let postal_codes = Vec::from_iter(codes.iter().map(|code| code.to_string()));
            let address = RqaAddress {
                civic: Some("12"),
                street: Some("Rue A"),
                postal_codes: &postal_codes,
                has_no_postal_code: true,
                point: POINT,
            };
            let expected =
                json!({ "addr:housenumber": "12", "addr:street": "Rue A", "addr:city": city });
            assert_eq!(names().osm_tags(&address), Some(expected), "{codes:?}");
        }
    }

    #[test]
    fn test_osm_tags_without_number_or_street() {
        let postal_codes = ["G4T 6A6".to_string()];
        for (civic, street) in [(None, Some("Rue A")), (Some("12"), None)] {
            let address = RqaAddress {
                civic,
                street,
                postal_codes: &postal_codes,
                has_no_postal_code: false,
                point: POINT,
            };
            assert_eq!(names().osm_tags(&address), None, "{address:?}");
        }
    }
}
