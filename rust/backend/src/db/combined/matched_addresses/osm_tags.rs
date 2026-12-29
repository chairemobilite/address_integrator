//! OSM tags of the combined addresses, for the tools adding them in OSM: the copies and edits of the UI and the
//! address validation of the iD editor.

use super::*;

/// Address tags of an OSM element of a combined address, none for an address not combined or whose combined street has
/// no name yet. An address without a single RQA postal code has no `addr:postcode`: the whole address being required in
/// OSM, it is not to add there before its postal code is known. The units are not in OSM, as decided with the OSM
/// community of Quebec.
///
/// * `properties` - Properties of the address (see `get_matched_addresses_geojson`)
pub(super) fn osm_tags(properties: &Value) -> Option<Value> {
    if properties["combinee"] != true {
        return None;
    }
    let text = |property: &str| properties[property].as_str();
    let civic = properties["numero"].as_i64()?;
    // The discriminator of the street goes in the `official_name` of the OSM street: `addr:street` matches its `name`
    let street = text("rue")?.split(" (").next()?;
    let mut tags = json!({
        // With its civic suffix, a distinct address (1062A)
        "addr:housenumber": format!("{civic}{}", text("suffixe").unwrap_or_default()),
        "addr:street": street,
    });
    let others = [
        (
            "addr:postcode",
            text("code_postal").filter(|codes| !codes.contains(", ")),
        ),
        ("addr:city", text("ville")),
        ("addr:suburb", text("ancienne_municipalite")),
        ("addr:borough", text("arrondissement")),
    ];
    for (tag, value) in others {
        if let Some(value) = value {
            tags[tag] = json!(value);
        }
    }
    Some(tags)
}

/// Set the OSM tags of each address (`etiquettes_osm`, see `osm_tags`), null without tags
///
/// * `features` - Features of `get_matched_addresses_geojson`, with their other properties
pub(super) fn set_osm_tags(features: &mut [Value]) {
    for feature in features {
        let tags = osm_tags(&feature["properties"]);
        feature["properties"]["etiquettes_osm"] = json!(tags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_osm_tags() {
        // (description, properties changed on the address, tags changed, null when it has no longer the tag)
        let cases = [
            ("whole address", json!({}), json!({})),
            (
                "civic suffix",
                json!({ "suffixe": "A" }),
                json!({ "addr:housenumber": "50A" }),
            ),
            (
                "street in sections",
                json!({ "rue": "Chemin Central (Havre-aux-Maisons)" }),
                json!({ "addr:street": "Chemin Central" }),
            ),
            (
                "former municipality and borough",
                json!({ "ancienne_municipalite": "Fatima", "arrondissement": "Verdun" }),
                json!({ "addr:suburb": "Fatima", "addr:borough": "Verdun" }),
            ),
            (
                "no postal code",
                json!({ "code_postal": null }),
                json!({ "addr:postcode": null }),
            ),
            (
                "several postal codes",
                json!({ "code_postal": "G4T 6A6, G4T 6A7" }),
                json!({ "addr:postcode": null }),
            ),
            (
                "no city",
                json!({ "ville": null }),
                json!({ "addr:city": null }),
            ),
            (
                "units, which are not in OSM",
                json!({ "unites": "1, 2", "sans_unite": true }),
                json!({}),
            ),
        ];
        for (description, properties, tags) in cases {
            let mut features = [feature(&properties)];
            set_osm_tags(&mut features);
            let mut expected = json!({
                "addr:housenumber": "50",
                "addr:street": "Chemin Principal",
                "addr:postcode": "G4T 6A6",
                "addr:city": "Grosse-Île",
            });
            replace(&mut expected, &tags);
            expected
                .as_object_mut()
                .unwrap()
                .retain(|_, value| !value.is_null());
            assert_eq!(
                features[0]["properties"]["etiquettes_osm"], expected,
                "{description}"
            );
        }
    }

    #[test]
    fn test_set_osm_tags_without_tags() {
        for properties in [json!({ "rue": null }), json!({ "combinee": false })] {
            let mut features = [feature(&properties)];
            set_osm_tags(&mut features);
            let tags = features[0]["properties"].get("etiquettes_osm");
            assert_eq!(tags, Some(&Value::Null), "{properties}");
        }
    }

    /// Feature of a combined address with some of its properties changed
    fn feature(changes: &Value) -> Value {
        let mut properties = json!({
            "combinee": true,
            "numero": 50,
            "rue": "Chemin Principal",
            "code_postal": "G4T 6A6",
            "ville": "Grosse-Île",
        });
        replace(&mut properties, changes);
        json!({ "type": "Feature", "properties": properties })
    }

    /// Replace the values of an object by those of another one
    fn replace(object: &mut Value, changes: &Value) {
        for (key, value) in changes.as_object().unwrap() {
            object[key] = value.clone();
        }
    }
}
