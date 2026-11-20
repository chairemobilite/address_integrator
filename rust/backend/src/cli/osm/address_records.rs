//! OSM address records: split the `addr:housenumber` and unit tags, and build the database record

use geo_types::Point;
use serde_json::Value;
use shared::types::openstreetmap_addresses::DbOpenStreetMapAddressRecord;

/// Largest number of units of a range of `addr:flats` (`1-48`) read as one unit each. Chosen by us, above the
/// units of the largest buildings: a longer range is kept as a single value, probably not a range of units.
const MAX_FLATS_RANGE: u32 = 2000;

/// Units of an OSM element as a list separated by semicolons: those of its `addr:flats`, the tag of the units
/// behind a door or in a building (<https://wiki.openstreetmap.org/wiki/Key:addr:flats>), its ranges of numbers
/// being expanded (`;1-3;10` is `;1;2;3;10`, the leading semicolon being the address without unit). Its
/// `addr:unit`, the tag of a single unit, is not read.
///
/// * `flats` - `addr:flats` of the element, empty without it
pub(crate) fn element_units(flats: &str) -> String {
    if flats.trim().is_empty() {
        return String::new();
    }
    let range = |part: &str| -> Option<std::ops::RangeInclusive<u32>> {
        let (start, end) = part.split_once('-')?;
        let (start, end): (u32, u32) = (start.trim().parse().ok()?, end.trim().parse().ok()?);
        (start < end && end - start < MAX_FLATS_RANGE).then_some(start..=end)
    };
    flats
        .split(';')
        .flat_map(|part| match range(part) {
            Some(range) => range.map(|unit| unit.to_string()).collect(),
            None => vec![part.trim().to_string()],
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Utility function to parse housenumbers and units and determine how records should be created
pub(crate) fn parse_housenumber_and_units(
    housenumber_str: &str,
    unit_str: &str,
) -> (Vec<String>, Vec<String>, bool) {
    // Get housenumbers by splitting by commas or semicolons
    let housenumbers: Vec<String> = housenumber_str
        .split([',', ';'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Special handling for empty input
    if unit_str.is_empty() {
        // If there's no unit data, create one NULL unit per housenumber
        let units = vec![String::new(); housenumbers.len().max(1)];
        return (housenumbers, units, false);
    }

    // For single housenumber with empty/non-empty units, we need special handling
    if housenumbers.len() == 1 {
        // Split the units string and create the initial units list
        let parts: Vec<&str> = unit_str.split([',', ';']).collect();

        // Create unit entries, preserving empty strings (which will become NULL)
        let mut units: Vec<String> = Vec::new();
        let mut has_added_empty = false;

        for part in parts {
            let trimmed = part.trim().to_string();
            if trimmed.is_empty() {
                // Only add one empty unit regardless of how many there are
                if !has_added_empty {
                    units.push(String::new());
                    has_added_empty = true;
                }
            } else {
                // Always add non-empty units
                units.push(trimmed);
            }
        }

        // If all units were empty, ensure we have at least one empty unit
        if units.is_empty() {
            units.push(String::new());
        }

        return (housenumbers, units, false);
    }

    // For multiple housenumbers
    let raw_units: Vec<String> = unit_str
        .split([',', ';'])
        .map(|s| s.trim().to_string())
        .collect();

    // Check if housenumbers and units lengths mismatch
    let mismatch = housenumbers.len() > 1 && housenumbers.len() != raw_units.len();

    // For multiple housenumbers with matching units count, use as-is
    // For mismatches, the calling code will handle ignoring units
    (housenumbers, raw_units, mismatch)
}

/// OSM element (node, way or relation) with an address, as needed to create its address records
pub(crate) struct AddressElement<'a> {
    /// `node`, `way` or `relation`
    pub(crate) element_type: &'a str,
    pub(crate) id: i64,
    /// Point of a node, center of a way or relation
    pub(crate) lat: f64,
    pub(crate) lon: f64,
    pub(crate) tags: &'a serde_json::Map<String, Value>,
}

/// Create an address record of the OSM element, for one of its housenumbers and units
pub(crate) fn create_address_record(
    element: &AddressElement,
    municipality_code: Option<i32>,
    housenumber: Option<&str>,
    unit: Option<&str>,
) -> DbOpenStreetMapAddressRecord {
    let tags = element.tags;
    // Create a Point geometry
    let geog = Some(Point::new(element.lon, element.lat));

    DbOpenStreetMapAddressRecord {
        osm_id: format!("{}/{}", element.element_type, element.id),
        element_type: element.element_type.to_string(),
        element_id: element.id,
        municipality_code,
        entrance: tags
            .get("entrance")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        routing_entrance: tags
            .get("routing:entrance")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        housenumber: housenumber.map(|s| s.to_string()),
        unit: unit.map(|s| s.to_string()),
        flats: tags
            .get("addr:flats")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        street: tags
            .get("addr:street")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        city: tags
            .get("addr:city")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        borough: tags
            .get("addr:borough")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        province: tags
            .get("addr:province")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        country: tags
            .get("addr:country")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        postcode: tags
            .get("addr:postcode")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        state: tags
            .get("addr:state")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        suburb: tags
            .get("addr:suburb")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        district: tags
            .get("addr:district")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        full: tags
            .get("addr:full")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        floor: tags
            .get("addr:floor")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        door: tags
            .get("addr:door")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        block: tags
            .get("addr:block")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        place: tags
            .get("addr:place")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        hamlet: tags
            .get("addr:hamlet")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        neighbourhood: tags
            .get("addr:neighbourhood")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        quarter: tags
            .get("addr:quarter")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        subdistrict: tags
            .get("addr:subdistrict")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        plot: tags
            .get("addr:plot")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        block_number: tags
            .get("addr:block_number")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        geog,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_element_units() {
        // (case, `addr:flats`; expected)
        let cases = [
            ("without units", "", ""),
            ("single unit", "2", "2"),
            ("list of flats", "1;2;A", "1;2;A"),
            ("range", "97-99", "97;98;99"),
            ("ranges and units", "3-5; 10 ;14", "3;4;5;10;14"),
            ("address without unit", ";1-2", ";1;2"),
            ("not a range of numbers", "A-1;2-B", "A-1;2-B"),
            ("decreasing range", "5-3", "5-3"),
            ("range too long", "1-5000", "1-5000"),
        ];
        for (label, flats, expected) in cases {
            assert_eq!(element_units(flats), expected, "{label}");
        }
    }

    #[test]
    fn test_parse_housenumber_and_unit_combinations() {
        // Test helper function to mimic record generation logic using our shared parse function
        fn generate_records(
            osm_id: i64,
            housenumber_str: &str,
            unit_str: &str,
        ) -> Vec<DbOpenStreetMapAddressRecord> {
            // Create a sample OSM address node
            let osm_id_str = format!("node/{}", osm_id);
            // Parse using the shared utility function
            let (housenumbers, units, mismatch) =
                parse_housenumber_and_units(housenumber_str, unit_str);

            let mut records = Vec::new();

            if mismatch {
                // In case of mismatch, only use housenumbers and ignore units
                for housenumber in &housenumbers {
                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: None, // No unit in case of mismatch
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                        geog: Some(Point::new(0.0, 0.0)),
                    });
                }
            } else if housenumbers.is_empty() {
                // No housenumbers, create a record with NULL housenumber
                records.push(DbOpenStreetMapAddressRecord {
                    osm_id: osm_id_str.clone(),
                    element_type: "node".to_string(),
                    element_id: osm_id,
                    municipality_code: None,
                    entrance: Some("yes".to_string()),
                    routing_entrance: None,
                    housenumber: None,
                    unit: None,
                    flats: None,
                    street: Some("Test Street".to_string()),
                    city: None,
                    borough: None,
                    province: None,
                    country: None,
                    postcode: None,
                    state: None,
                    suburb: None,
                    district: None,
                    full: None,
                    floor: None,
                    door: None,
                    block: None,
                    place: None,
                    hamlet: None,
                    neighbourhood: None,
                    quarter: None,
                    subdistrict: None,
                    plot: None,
                    block_number: None,
                    geog: Some(Point::new(0.0, 0.0)),
                });
            } else if housenumbers.len() == 1 && units.len() > 1 {
                // Special case: One housenumber with multiple units
                let housenumber = &housenumbers[0];

                // Create one record for each unit
                for unit in &units {
                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: if unit.is_empty() {
                            None
                        } else {
                            Some(unit.clone())
                        },
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                        geog: Some(Point::new(0.0, 0.0)),
                    });
                }
            } else {
                // Create records for each housenumber and corresponding unit
                for (idx, housenumber) in housenumbers.iter().enumerate() {
                    // Get the corresponding unit or an empty string
                    let unit = if idx < units.len() {
                        units[idx].clone()
                    } else {
                        String::new()
                    };

                    records.push(DbOpenStreetMapAddressRecord {
                        osm_id: osm_id_str.clone(),
                        element_type: "node".to_string(),
                        element_id: osm_id,
                        municipality_code: None,
                        entrance: Some("yes".to_string()),
                        routing_entrance: None,
                        housenumber: if housenumber.is_empty() {
                            None
                        } else {
                            Some(housenumber.clone())
                        },
                        unit: if unit.is_empty() {
                            None
                        } else {
                            Some(unit.clone())
                        },
                        flats: None,
                        street: Some("Test Street".to_string()),
                        city: None,
                        borough: None,
                        province: None,
                        country: None,
                        postcode: None,
                        state: None,
                        suburb: None,
                        district: None,
                        full: None,
                        floor: None,
                        door: None,
                        block: None,
                        place: None,
                        hamlet: None,
                        neighbourhood: None,
                        quarter: None,
                        subdistrict: None,
                        plot: None,
                        block_number: None,
                        geog: Some(Point::new(0.0, 0.0)),
                    });
                }
            }

            records
        }

        // Case 1: Single housenumber, no unit
        let records = generate_records(1, "123", "");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, Some("123".to_string()));
        assert_eq!(records[0].unit, None);

        // Case 2: Single housenumber, single unit
        let records = generate_records(2, "456", "A");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, Some("456".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));

        // Case 3: Single housenumber, multiple units (semicolon separated)
        let records = generate_records(3, "789", "A;B;C");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("789".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));
        assert_eq!(records[1].housenumber, Some("789".to_string()));
        assert_eq!(records[1].unit, Some("B".to_string()));
        assert_eq!(records[2].housenumber, Some("789".to_string()));
        assert_eq!(records[2].unit, Some("C".to_string()));

        // Case 4: Single housenumber, multiple units (comma separated)
        let records = generate_records(4, "101", "D,E,F");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("101".to_string()));
        assert_eq!(records[0].unit, Some("D".to_string()));
        assert_eq!(records[1].housenumber, Some("101".to_string()));
        assert_eq!(records[1].unit, Some("E".to_string()));
        assert_eq!(records[2].housenumber, Some("101".to_string()));
        assert_eq!(records[2].unit, Some("F".to_string()));

        // Case 5: Multiple housenumbers (semicolon separated), no unit
        let records = generate_records(5, "111;112;113", "");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("111".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("112".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("113".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 6: Multiple housenumbers (comma separated), no unit
        let records = generate_records(6, "121,122,123", "");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("121".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("122".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("123".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 7: Multiple housenumbers with matching units
        let records = generate_records(7, "131;132;133", "G;H;I");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("131".to_string()));
        assert_eq!(records[0].unit, Some("G".to_string()));
        assert_eq!(records[1].housenumber, Some("132".to_string()));
        assert_eq!(records[1].unit, Some("H".to_string()));
        assert_eq!(records[2].housenumber, Some("133".to_string()));
        assert_eq!(records[2].unit, Some("I".to_string()));

        // Case 8: Multiple housenumbers with mismatched units (more housenumbers than units)
        // Should ignore units and create records with just housenumbers
        let records = generate_records(8, "141;142;143", "J;K");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("141".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("142".to_string()));
        assert_eq!(records[1].unit, None);
        assert_eq!(records[2].housenumber, Some("143".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 9: Multiple housenumbers with mismatched units (more units than housenumbers)
        // Should ignore units and create records with just housenumbers
        let records = generate_records(9, "151;152", "L;M;N");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].housenumber, Some("151".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("152".to_string()));
        assert_eq!(records[1].unit, None);

        // Case 10: Empty housenumber
        // This case should not happen since we import only nodes with housenumber not null
        let records = generate_records(10, "", "");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, None);
        assert_eq!(records[0].unit, None);

        // Case 11: Empty housenumber but with units (should create a record with null housenumber)
        // This case should not happen since we import only nodes with housenumber not null
        let records = generate_records(11, "", "O;P;Q");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].housenumber, None);
        assert_eq!(records[0].unit, None);

        // Case 12: Single housenumber (using semicolons) should ignore repeated empty units
        let records = generate_records(12, "160", ";;R;;S;");
        assert_eq!(records.len(), 3); // We expect 3 records: 1 empty + "R" + "S"
        assert_eq!(records[0].housenumber, Some("160".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("160".to_string()));
        assert_eq!(records[1].unit, Some("R".to_string()));
        assert_eq!(records[2].housenumber, Some("160".to_string()));
        assert_eq!(records[2].unit, Some("S".to_string()));

        // Case 13: Mix of semicolons and commas
        let records = generate_records(13, "170;171,172", "T,U;V");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("170".to_string()));
        assert_eq!(records[0].unit, Some("T".to_string()));
        assert_eq!(records[1].housenumber, Some("171".to_string()));
        assert_eq!(records[1].unit, Some("U".to_string()));
        assert_eq!(records[2].housenumber, Some("172".to_string()));
        assert_eq!(records[2].unit, Some("V".to_string()));

        // Case 14: empty units for some housenumbers
        let records = generate_records(14, "1234", ";A;B");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("1234".to_string()));
        assert_eq!(records[1].unit, Some("A".to_string()));
        assert_eq!(records[2].housenumber, Some("1234".to_string()));
        assert_eq!(records[2].unit, Some("B".to_string()));

        // Case 15: empty units for some housenumbers
        let records = generate_records(15, "1234", "A;B;");
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, Some("A".to_string()));
        assert_eq!(records[1].housenumber, Some("1234".to_string()));
        assert_eq!(records[1].unit, Some("B".to_string()));
        assert_eq!(records[2].housenumber, Some("1234".to_string()));
        assert_eq!(records[2].unit, None);

        // Case 16: empty units for some housenumbers
        let records = generate_records(16, "1234;2345", ";C");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].housenumber, Some("1234".to_string()));
        assert_eq!(records[0].unit, None);
        assert_eq!(records[1].housenumber, Some("2345".to_string()));
        assert_eq!(records[1].unit, Some("C".to_string()));
    }
}
