//! Addresses of a whole municipality left to validate in the address validation, whatever the map view

use super::*;

/// Addresses of a municipality left to validate
#[derive(Debug, PartialEq, Serialize)]
pub struct ToValidate {
    /// Number of addresses not combined, without decision and not reported
    count: usize,
    /// The first of them from south to north, then by street name and civic number, to open in the UI
    first: Option<Value>,
}

/// Addresses of the municipality left to validate: its features of the address validation (see
/// `get_matched_addresses_geojson`) not combined, without decision and not reported to the RQA or the MAMH, an
/// address ignored automatically being decided. All the addresses of the municipality are matched: long in a
/// large one.
pub async fn get_addresses_to_validate(municipality_code: i32) -> Result<ToValidate> {
    Ok(to_validate(
        matched_features(
            Area::Municipality(municipality_code),
            WantedAddresses::NotCombined,
        )
        .await?,
    ))
}

/// Street name and civic number of an address feature
fn street_and_civic(feature: &Value) -> (Option<&str>, Option<i64>) {
    let properties = &feature["properties"];
    (
        properties["odonyme"].as_str(),
        properties["numero"].as_i64(),
    )
}

/// Latitude of the point of an address feature
fn latitude(feature: &Value) -> Option<f64> {
    feature["geometry"]["coordinates"][1].as_f64()
}

/// The features not combined, without decision and not reported (`signalee`, `signalee_mamh`)
fn to_validate(features: Vec<Value>) -> ToValidate {
    let remaining: Vec<Value> = features
        .into_iter()
        .filter(|feature| {
            let properties = &feature["properties"];
            properties["combinee"] == false
                && properties["decision"].is_null()
                && properties["signalee"] != true
                && properties["signalee_mamh"] != true
        })
        .collect();
    ToValidate {
        count: remaining.len(),
        first: remaining.into_iter().min_by(|a, b| {
            latitude(a)
                .partial_cmp(&latitude(b))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| street_and_civic(a).cmp(&street_and_civic(b)))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(
        combined: bool,
        decision: Option<&str>,
        street: &str,
        civic: i32,
        latitude: f64,
    ) -> Value {
        json!({
            "type": "Feature",
            "geometry": { "type": "Point", "coordinates": [-61.5, latitude] },
            "properties": {
                "combinee": combined,
                "decision": decision,
                "odonyme": street,
                "numero": civic,
            },
        })
    }

    #[test]
    fn test_to_validate() {
        let combined = feature(true, None, "Rue A", 1, 47.1);
        let ignored = feature(false, Some("ignore"), "Rue A", 2, 47.1);
        let postponed = feature(false, Some("postpone"), "Rue A", 3, 47.1);
        let on_b = feature(false, None, "Rue B", 4, 47.5);
        let on_a_10 = feature(false, None, "Rue A", 10, 47.5);
        let on_a_9 = feature(false, None, "Rue A", 9, 47.5);
        let north_on_a = feature(false, None, "Rue A", 1, 47.6);
        let south_on_c = feature(false, None, "Rue C", 20, 47.4);
        // Reported only, to the RQA or the MAMH
        let reported = |flag: &str| {
            let mut feature = feature(false, None, "Rue A", 5, 47.1);
            feature["properties"][flag] = json!(true);
            feature
        };
        let (reported_rqa, reported_mamh) = (reported("signalee"), reported("signalee_mamh"));
        // (description, features, expected count, expected first)
        let cases: Vec<(&str, Vec<&Value>, usize, Option<&Value>)> = vec![
            ("no address", vec![], 0, None),
            (
                "combined or decided only",
                vec![&combined, &ignored, &postponed],
                0,
                None,
            ),
            (
                "reported only",
                vec![&reported_rqa, &reported_mamh],
                0,
                None,
            ),
            (
                "one not combined without decision",
                vec![&combined, &on_b, &ignored],
                1,
                Some(&on_b),
            ),
            (
                "at the same latitude, first by street, then by civic number as a number",
                vec![&on_b, &on_a_10, &postponed, &on_a_9],
                3,
                Some(&on_a_9),
            ),
            (
                "first from south to north, whatever the street and the civic number",
                vec![&north_on_a, &on_a_9, &south_on_c],
                3,
                Some(&south_on_c),
            ),
        ];
        for (description, features, count, first) in cases {
            assert_eq!(
                to_validate(features.into_iter().cloned().collect()),
                ToValidate {
                    count,
                    first: first.cloned(),
                },
                "{description}"
            );
        }
    }
}
