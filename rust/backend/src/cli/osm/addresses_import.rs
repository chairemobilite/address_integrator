//! OSM addresses import: parse the Overpass response, keep the addresses inside the municipality
//! and insert them by batch

use anyhow::{Context, Result};
use serde_json::Value;
use shared::types::openstreetmap_addresses::DbOpenStreetMapAddressRecord;
use sqlx::{Pool, Postgres, Transaction};
use std::fs::File;
use std::io::Write;

use crate::cli::import_common::create_progress_bar;
use crate::cli::osm::address_records::{create_address_record, parse_housenumber_and_units};
use crate::db::openstreetmap::municipality_polygon::points_in_municipality;

/// OSM entrance node with an address, as needed to create its address records
struct EntranceNode<'a> {
    id: i64,
    lat: f64,
    lon: f64,
    tags: &'a serde_json::Map<String, Value>,
}

/// Whether the Overpass element is a node with a housenumber, a street and an entrance tag
fn is_address_entrance(element: &Value) -> bool {
    element["type"].as_str().unwrap_or("") == "node"
        && element["tags"]["addr:housenumber"].is_string()
        && element["tags"]["addr:street"].is_string()
        && (element["tags"]["entrance"].is_string()
            || element["tags"]["routing:entrance"].is_string())
}

/// The entrance node, `None` when its id or coordinates are missing (it is skipped rather than
/// imported as `node/0` at (0, 0))
fn entrance_node(element: &Value) -> Option<EntranceNode<'_>> {
    Some(EntranceNode {
        id: element["id"].as_i64()?,
        lat: element["lat"].as_f64()?,
        lon: element["lon"].as_f64()?,
        tags: element["tags"].as_object()?,
    })
}

/// Process addresses data from OSM Overpass API
pub(crate) async fn process_addresses_data(
    response_text: String,
    batch_size: usize,
    dry_run: bool,
    addresses_table: &str,
    schema: &str,
    pool: Option<&Pool<Postgres>>,
    output_file: Option<String>,
    municipality_code: Option<i32>,
) -> Result<(usize, usize)> {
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

    // Extract nodes with address tags
    let entrances: Vec<&Value> = elements.iter().filter(|e| is_address_entrance(e)).collect();
    let mut addresses: Vec<EntranceNode> =
        entrances.iter().filter_map(|e| entrance_node(e)).collect();
    let incomplete_count = entrances.len() - addresses.len();
    if incomplete_count > 0 {
        println!(
            "Warning: skipped {} address entrances without id or coordinates",
            incomplete_count
        );
    }

    // The rings sent to Overpass are buffered and have no holes: keep the entrances within the exact boundary
    if let Some(code) = municipality_code {
        let points: Vec<(f64, f64)> = addresses.iter().map(|node| (node.lon, node.lat)).collect();
        let mut inside = points_in_municipality(&points, code).await?.into_iter();
        addresses.retain(|_| inside.next().unwrap_or(false));
    }

    println!(
        "Found {} addresses with housenumber, street, and either entrance or routing:entrance tags",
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

    // Replace the existing records of the imported nodes, in one query
    if let Some(tx) = transaction.as_mut() {
        let osm_ids: Vec<String> = addresses
            .iter()
            .map(|address| format!("node/{}", address.id))
            .collect();
        sqlx::query(&format!(
            "DELETE FROM \"{}\".\"{}\" WHERE osm_id = ANY($1)",
            schema, addresses_table
        ))
        .bind(&osm_ids)
        .execute(&mut **tx)
        .await
        .context("Failed to delete the existing records of the imported OSM nodes")?;
    }

    for (i, address) in addresses.iter().enumerate() {
        // Update progress
        progress_bar.set_position(i as u64 + 1);

        // Extract address data
        let osm_id = format!("node/{}", address.id);
        let element_id = address.id;
        let tags_obj = address.tags;
        let lat = address.lat;
        let lon = address.lon;

        // Parse housenumbers and units using shared utility function
        let housenumber_str = tags_obj
            .get("addr:housenumber")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let unit_str = tags_obj
            .get("addr:unit")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let (housenumbers, units, mismatch) =
            parse_housenumber_and_units(housenumber_str, unit_str);

        // Log warning for mismatched housenumbers and units
        if mismatch {
            println!("Warning: OSM ID {} has mismatched housenumber ({}) and unit ({}) counts. Housenumbers: {:?}, Units: {:?}",
                osm_id, housenumbers.len(), units.len(), housenumbers, units);

            // Log to error file if path is available
            if let Some(log_path) = &error_log_path {
                let error_msg = format!("OSM ID {} has mismatched housenumber ({}) and unit ({}) counts. Housenumbers: {:?}, Units: {:?}\n",
                    osm_id, housenumbers.len(), units.len(), housenumbers, units);

                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log_path)
                {
                    if let Err(e) = std::io::Write::write_all(&mut file, error_msg.as_bytes()) {
                        println!("Warning: Failed to write to error log file: {}", e);
                    }
                }
            }
        }

        // Handle housenumber/unit combinations
        if mismatch {
            // If there's a mismatch, create one record per housenumber without units
            for housenumber in &housenumbers {
                let address_record = create_address_record(
                    &osm_id,
                    "node",
                    element_id,
                    tags_obj,
                    municipality_code,
                    Some(housenumber),
                    None, // No unit in case of mismatch
                    lat,
                    lon,
                );

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
            }
        } else if housenumbers.is_empty() {
            // No housenumbers, create a record with NULL housenumber
            let address_record = create_address_record(
                &osm_id,
                "node",
                element_id,
                tags_obj,
                municipality_code,
                None,
                None,
                lat,
                lon,
            );

            // Add to batch
            db_records.push(address_record);
            total_processed += 1;
        } else if housenumbers.len() == 1 && units.len() > 1 {
            // Special case: One housenumber with multiple units
            let housenumber = &housenumbers[0];

            // Create one record for each unit
            for unit in &units {
                let address_record = create_address_record(
                    &osm_id,
                    "node",
                    element_id,
                    tags_obj,
                    municipality_code,
                    Some(housenumber),
                    if unit.is_empty() { None } else { Some(unit) },
                    lat,
                    lon,
                );

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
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

                let address_record = create_address_record(
                    &osm_id,
                    "node",
                    element_id,
                    tags_obj,
                    municipality_code,
                    Some(housenumber),
                    if unit.is_empty() { None } else { Some(&unit) },
                    lat,
                    lon,
                );

                // Add to batch
                db_records.push(address_record);
                total_processed += 1;
            }
        }

        // Insert batch if needed
        if db_records.len() >= batch_size {
            if let Some(tx) = transaction.as_mut() {
                if !dry_run {
                    let inserted =
                        insert_addresses_batch(&mut db_records, addresses_table, schema, tx)
                            .await?;
                    total_inserted += inserted;
                }
            }
            db_records.clear();
        }
    }

    // Insert any remaining records
    if !db_records.is_empty() && !dry_run {
        if let Some(tx) = transaction.as_mut() {
            let inserted =
                insert_addresses_batch(&mut db_records, addresses_table, schema, tx).await?;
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
async fn insert_addresses_batch(
    records: &mut Vec<DbOpenStreetMapAddressRecord>,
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
    // This allows for multiple address records to be created for the same OSM node.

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
    let inserted = result.rows_affected() as usize;

    records.clear(); // Clear the vector after insertion

    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_entrance_node() {
        let tags =
            json!({"addr:housenumber": "12", "addr:street": "Rue Principale", "entrance": "main"});
        // (label, element, expected (id, lat, lon) when it is imported)
        let cases = [
            (
                "complete",
                json!({"type": "node", "id": 7, "lat": 45.5, "lon": -73.6, "tags": tags}),
                Some((7, 45.5, -73.6)),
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
                "no lon",
                json!({"type": "node", "id": 7, "lat": 45.5, "tags": tags}),
                None,
            ),
            (
                "text id",
                json!({"type": "node", "id": "7", "lat": 45.5, "lon": -73.6, "tags": tags}),
                None,
            ),
        ];
        for (label, element, expected) in cases {
            assert!(is_address_entrance(&element), "{label}");
            let node = entrance_node(&element).map(|n| (n.id, n.lat, n.lon));
            assert_eq!(node, expected, "{label}");
        }
    }

    #[test]
    fn test_is_address_entrance() {
        let cases = [
            (
                "entrance",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "addr:street": "Rue A", "entrance": "yes"}}),
                true,
            ),
            (
                "routing entrance",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "addr:street": "Rue A", "routing:entrance": "main"}}),
                true,
            ),
            (
                "no entrance",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "addr:street": "Rue A"}}),
                false,
            ),
            (
                "no street",
                json!({"type": "node", "tags": {"addr:housenumber": "1", "entrance": "yes"}}),
                false,
            ),
            (
                "way",
                json!({"type": "way", "tags": {"addr:housenumber": "1", "addr:street": "Rue A", "entrance": "yes"}}),
                false,
            ),
        ];
        for (label, element, expected) in cases {
            assert_eq!(is_address_entrance(&element), expected, "{label}");
        }
    }
}
