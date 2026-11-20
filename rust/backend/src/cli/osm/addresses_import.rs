//! OSM addresses import: parse the Overpass response, keep the addresses inside the municipality
//! and insert them by batch

use anyhow::{Context, Result};
use serde_json::Value;
use shared::types::openstreetmap_addresses::DbOpenStreetMapAddressRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::Write;

use crate::cli::import_common::create_progress_bar;
use crate::cli::osm::address_records::{
    create_address_record, element_units, parse_housenumber_and_units, AddressElement,
};
use crate::db::openstreetmap::connection::{get_addresses_table, get_schema};
use crate::db::openstreetmap::municipality_polygon::points_in_municipality;

/// Whether the Overpass element is a node, a way or a relation with a housenumber
fn is_address_element(element: &Value) -> bool {
    matches!(element["type"].as_str(), Some("node" | "way" | "relation"))
        && element["tags"]["addr:housenumber"].is_string()
}

/// The element with its point, `None` when its id or coordinates are missing (it is skipped rather
/// than imported at (0, 0)). The point of a way or relation is its center (Overpass `out center`).
fn address_element(element: &Value) -> Option<AddressElement<'_>> {
    let element_type = element["type"].as_str()?;
    let point = if element_type == "node" {
        element
    } else {
        &element["center"]
    };
    Some(AddressElement {
        element_type,
        id: element["id"].as_i64()?,
        lat: point["lat"].as_f64()?,
        lon: point["lon"].as_f64()?,
        tags: element["tags"].as_object()?,
    })
}

/// The elements with an address of an Overpass response, and the number of those skipped without id or
/// coordinates
///
/// * `elements` - Elements of the Overpass response
pub(crate) fn address_elements(elements: &[Value]) -> (Vec<AddressElement<'_>>, usize) {
    let with_address: Vec<&Value> = elements.iter().filter(|e| is_address_element(e)).collect();
    let addresses: Vec<AddressElement> = with_address
        .iter()
        .filter_map(|e| address_element(e))
        .collect();
    let incomplete = with_address.len() - addresses.len();
    (addresses, incomplete)
}

/// Keep the addresses within the exact boundary of the municipality: the rings sent to Overpass are
/// buffered and have no holes
///
/// * `addresses` - Addresses of the Overpass response
/// * `municipality_code` - Municipality of the import
pub(crate) async fn keep_in_municipality(
    addresses: &mut Vec<AddressElement<'_>>,
    municipality_code: i32,
) -> Result<()> {
    let points: Vec<(f64, f64)> = addresses.iter().map(|a| (a.lon, a.lat)).collect();
    let mut inside = points_in_municipality(&points, municipality_code)
        .await?
        .into_iter();
    addresses.retain(|_| inside.next().unwrap_or(false));
    Ok(())
}

/// Address records of an OSM element, one per housenumber and unit, and the warning when the numbers of
/// housenumbers and units differ (one record per housenumber is then created, without unit)
///
/// * `address` - OSM element with an address
/// * `municipality_code` - Municipality of the import, if any
pub(crate) fn element_records(
    address: &AddressElement,
    municipality_code: Option<i32>,
) -> (Vec<DbOpenStreetMapAddressRecord>, Option<String>) {
    let osm_id = format!("{}/{}", address.element_type, address.id);
    let tags_obj = address.tags;

    // Parse housenumbers and units using shared utility function
    let housenumber_str = tags_obj
        .get("addr:housenumber")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let flats = tags_obj.get("addr:flats").and_then(|v| v.as_str());
    let unit_str = element_units(flats.unwrap_or_default());
    let (housenumbers, units, mismatch) = parse_housenumber_and_units(housenumber_str, &unit_str);
    let record = |housenumber: Option<&str>, unit: Option<&str>| {
        create_address_record(address, municipality_code, housenumber, unit)
    };

    // Handle housenumber/unit combinations
    if mismatch {
        // If there's a mismatch, create one record per housenumber without units
        let message = format!("OSM ID {} has mismatched housenumber ({}) and unit ({}) counts. Housenumbers: {:?}, Units: {:?}",
            osm_id, housenumbers.len(), units.len(), housenumbers, units);
        let records = housenumbers.iter().map(|h| record(Some(h), None)).collect();
        return (records, Some(message));
    }
    let records = if housenumbers.is_empty() {
        // No housenumbers, create a record with NULL housenumber
        vec![record(None, None)]
    } else if housenumbers.len() == 1 && units.len() > 1 {
        // Special case: One housenumber with multiple units, one record for each unit
        units
            .iter()
            .map(|unit| {
                record(
                    Some(&housenumbers[0]),
                    Some(unit.as_str()).filter(|u| !u.is_empty()),
                )
            })
            .collect()
    } else {
        // Create records for each housenumber and corresponding unit
        housenumbers
            .iter()
            .enumerate()
            .map(|(idx, housenumber)| {
                let unit = units.get(idx).filter(|u| !u.is_empty());
                record(Some(housenumber), unit.map(String::as_str))
            })
            .collect()
    };
    (records, None)
}

/// Process addresses data from OSM Overpass API
pub(crate) async fn process_addresses_data(
    response_text: String,
    batch_size: usize,
    dry_run: bool,
    pool: Option<&Pool<Postgres>>,
    output_file: Option<String>,
    municipality_code: Option<i32>,
) -> Result<(usize, usize)> {
    let (schema, addresses_table) = (get_schema(), get_addresses_table());

    // Format output paths at the beginning to avoid ownership issues
    let data_output_path = output_file.clone();
    let error_log_path = output_file.map(|path| format!("{}_errors.log", path));

    // Add response size debug output
    println!("Addresses response: received {} bytes", response_text.len());

    // Save to output file if requested
    if let Some(file_path) = &data_output_path {
        if let Ok(mut file) = File::create(file_path) {
            if let Err(e) = file.write_all(response_text.as_bytes()) {
                println!("Warning: Failed to write to output file: {}", e);
            } else {
                println!("Data saved to {}", file_path);
            }
        }
    }

    let response_json: serde_json::Value = serde_json::from_str(&response_text)
        .context("Failed to parse Overpass API response as JSON")?;

    // Extract elements from the JSON
    let elements = response_json["elements"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("No elements found in Overpass API response"))?;

    println!("Found {} OSM elements in response", elements.len());

    let (mut addresses, incomplete_count) = address_elements(elements);
    if incomplete_count > 0 {
        println!(
            "Warning: skipped {} addresses without id or coordinates",
            incomplete_count
        );
    }
    if let Some(code) = municipality_code {
        keep_in_municipality(&mut addresses, code).await?;
    }

    println!(
        "Found {} addresses with a housenumber (nodes, ways and relations)",
        addresses.len()
    );

    // Create a progress bar
    let progress_bar = create_progress_bar(addresses.len() as u64, "Processing addresses");

    // Process addresses
    let mut total_processed = 0;
    let mut total_inserted = 0;
    let mut db_records: Vec<DbOpenStreetMapAddressRecord> = Vec::new();

    // Begin database transaction if not in dry run mode
    let mut transaction = if !dry_run && pool.is_some() {
        if let Some(p) = pool {
            Some(
                p.begin()
                    .await
                    .context("Failed to start database transaction")?,
            )
        } else {
            None
        }
    } else {
        None
    };

    // Replace the existing records of the imported elements, in one query
    if let Some(tx) = transaction.as_mut() {
        let osm_ids: Vec<String> = addresses
            .iter()
            .map(|address| format!("{}/{}", address.element_type, address.id))
            .collect();
        sqlx::query(&format!(
            "DELETE FROM \"{}\".\"{}\" WHERE osm_id = ANY($1)",
            schema, addresses_table
        ))
        .bind(&osm_ids)
        .execute(&mut **tx)
        .await
        .context("Failed to delete the existing records of the imported OSM elements")?;
    }

    for (i, address) in addresses.iter().enumerate() {
        // Update progress
        progress_bar.set_position(i as u64 + 1);

        let (records, mismatch) = element_records(address, municipality_code);
        // Log warning for mismatched housenumbers and units
        if let Some(message) = mismatch {
            println!("Warning: {}", message);

            // Log to error file if path is available
            if let Some(log_path) = &error_log_path {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log_path)
                {
                    if let Err(e) = writeln!(file, "{}", message) {
                        println!("Warning: Failed to write to error log file: {}", e);
                    }
                }
            }
        }
        total_processed += records.len();
        db_records.extend(records);

        // Insert batch if needed
        if db_records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    let inserted =
                        insert_addresses_batch(&db_records, addresses_table, schema, tx).await?;
                    total_inserted += inserted;
                }
            }
            db_records.clear();
        }
    }

    // Insert any remaining records
    if !db_records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            let inserted = insert_addresses_batch(&db_records, addresses_table, schema, tx).await?;
            total_inserted += inserted;
        }
    }

    // Commit transaction
    if let Some(tx) = transaction {
        tx.commit().await.context("Failed to commit transaction")?;
    }

    // Finish progress bar
    progress_bar.finish_with_message(format!("Processed {} addresses", total_processed));

    Ok((total_processed, total_inserted))
}

/// Insert a batch of addresses records
pub(crate) async fn insert_addresses_batch(
    records: &[DbOpenStreetMapAddressRecord],
    table_name: &str,
    schema: &str,
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<usize> {
    if records.is_empty() {
        return Ok(0);
    }

    // Create a multi-row insert query
    let mut query_builder = format!("INSERT INTO \"{}\".\"{}\"", schema, table_name);
    query_builder.push_str(
        " (\"osm_id\", \"element_type\", \"element_id\", \"municipality_code\", \"entrance\", \"routing_entrance\", \"housenumber\", \"unit\", \"flats\", \"street\", \"city\", \"borough\", \"province\", \"country\", \"postcode\", ",
    );
    query_builder.push_str(
        "\"state\", \"suburb\", \"district\", \"full\", \"floor\", \"door\", \"block\", \"place\", \"hamlet\", \"neighbourhood\", \"quarter\", \"subdistrict\", \"plot\", \"block_number\", \"geog\") VALUES ",
    );

    // Build placeholders for each row
    let mut param_index = 1;
    let mut value_placeholders = Vec::new();

    for _ in 0..records.len() {
        let placeholders = format!(
            "(${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ${}, ST_GeomFromText(${}, 4326))",
            param_index,
            param_index + 1,
            param_index + 2,
            param_index + 3,
            param_index + 4,
            param_index + 5,
            param_index + 6,
            param_index + 7,
            param_index + 8,
            param_index + 9,
            param_index + 10,
            param_index + 11,
            param_index + 12,
            param_index + 13,
            param_index + 14,
            param_index + 15,
            param_index + 16,
            param_index + 17,
            param_index + 18,
            param_index + 19,
            param_index + 20,
            param_index + 21,
            param_index + 22,
            param_index + 23,
            param_index + 24,
            param_index + 25,
            param_index + 26,
            param_index + 27,
            param_index + 28,
            param_index + 29
        );
        value_placeholders.push(placeholders);
        param_index += 30;
    }

    query_builder.push_str(&value_placeholders.join(", "));

    // Note: Since we want to support multiple records with the same osm_id but different
    // housenumber/unit combinations, we're not using an ON CONFLICT clause here.
    // This allows for multiple address records to be created for the same OSM element.

    // Build query and bind parameters
    let mut query = sqlx::query(&query_builder);

    for record in records.iter() {
        // Convert geo::Point to WKT format for PostgreSQL
        let wkt = record
            .geog
            .as_ref()
            .map(|point| format!("POINT({} {})", point.x(), point.y()));

        query = query
            .bind(&record.osm_id)
            .bind(&record.element_type)
            .bind(record.element_id)
            .bind(record.municipality_code)
            .bind(&record.entrance)
            .bind(&record.routing_entrance)
            .bind(&record.housenumber)
            .bind(&record.unit)
            .bind(&record.flats)
            .bind(&record.street)
            .bind(&record.city)
            .bind(&record.borough)
            .bind(&record.province)
            .bind(&record.country)
            .bind(&record.postcode)
            .bind(&record.state)
            .bind(&record.suburb)
            .bind(&record.district)
            .bind(&record.full)
            .bind(&record.floor)
            .bind(&record.door)
            .bind(&record.block)
            .bind(&record.place)
            .bind(&record.hamlet)
            .bind(&record.neighbourhood)
            .bind(&record.quarter)
            .bind(&record.subdistrict)
            .bind(&record.plot)
            .bind(&record.block_number)
            .bind(wkt);
    }

    let result = query.execute(&mut **transaction).await?;
    Ok(result.rows_affected() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_address_element() {
        let tags = json!({"addr:housenumber": "12", "addr:street": "Rue Principale"});
        let center = json!({"lat": 45.5, "lon": -73.6});
        // (label, element, expected (type, id, lat, lon) when it is imported)
        let cases = [
            (
                "node",
                json!({"type": "node", "id": 7, "lat": 45.5, "lon": -73.6, "tags": tags}),
                Some(("node", 7, 45.5, -73.6)),
            ),
            (
                "way, at its center",
                json!({"type": "way", "id": 8, "center": center, "tags": tags}),
                Some(("way", 8, 45.5, -73.6)),
            ),
            (
                "relation, at its center",
                json!({"type": "relation", "id": 9, "center": center, "tags": tags}),
                Some(("relation", 9, 45.5, -73.6)),
            ),
            (
                "way without center",
                json!({"type": "way", "id": 8, "lat": 45.5, "lon": -73.6, "tags": tags}),
                None,
            ),
            (
                "no id",
                json!({"type": "node", "lat": 45.5, "lon": -73.6, "tags": tags}),
                None,
            ),
            (
                "no lat",
                json!({"type": "node", "id": 7, "lon": -73.6, "tags": tags}),
                None,
            ),
            (
                "text id",
                json!({"type": "node", "id": "7", "lat": 45.5, "lon": -73.6, "tags": tags}),
                None,
            ),
        ];
        for (label, element, expected) in cases {
            assert!(is_address_element(&element), "{label}");
            let found = address_element(&element).map(|a| (a.element_type, a.id, a.lat, a.lon));
            assert_eq!(found, expected, "{label}");
        }
    }

    #[test]
    fn test_element_records_units() {
        // (label, unit tags of an element with the housenumber 12; expected unit of each of its records)
        let cases: Vec<(&str, Value, Vec<Option<&str>>)> = vec![
            ("without units", json!({}), vec![None]),
            ("single flat", json!({"addr:flats": "2"}), vec![Some("2")]),
            ("addr:unit, not read", json!({"addr:unit": "2"}), vec![None]),
            (
                "list of flats",
                json!({"addr:flats": "1;2"}),
                vec![Some("1"), Some("2")],
            ),
            (
                "range of flats, with the address without unit",
                json!({"addr:flats": ";1-3"}),
                vec![None, Some("1"), Some("2"), Some("3")],
            ),
            (
                "flats, with an addr:unit not read",
                json!({"addr:flats": "1;2", "addr:unit": "3"}),
                vec![Some("1"), Some("2")],
            ),
        ];
        for (label, unit_tags, expected) in cases {
            let mut tags = json!({"addr:housenumber": "12", "addr:street": "Rue Principale"});
            for (key, value) in unit_tags.as_object().unwrap() {
                tags[key] = value.clone();
            }
            let element = json!({"type": "node", "id": 7, "lat": 45.5, "lon": -73.6, "tags": tags});
            let (records, warning) = element_records(&address_element(&element).unwrap(), None);
            let units: Vec<Option<&str>> = records.iter().map(|r| r.unit.as_deref()).collect();
            assert_eq!(units, expected, "{label}");
            assert_eq!(warning, None, "{label}");
        }
    }

    #[test]
    fn test_is_address_element() {
        let cases = [
            (
                "node",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "addr:street": "Rue A"}}),
                true,
            ),
            (
                "entrance",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "entrance": "yes"}}),
                true,
            ),
            (
                "way, without street (addr:place)",
                json!({"type": "way", "tags": {"addr:housenumber": "1", "addr:place": "Havre-Aubert"}}),
                true,
            ),
            (
                "relation",
                json!({"type": "relation", "tags": {"addr:housenumber": "1"}}),
                true,
            ),
            (
                "no housenumber",
                json!({"type": "node", "tags": {"addr:street": "Rue A", "entrance": "yes"}}),
                false,
            ),
            (
                "area",
                json!({"type": "area", "tags": {"addr:housenumber": "1"}}),
                false,
            ),
        ];
        for (label, element, expected) in cases {
            assert_eq!(is_address_element(&element), expected, "{label}");
        }
    }
}
