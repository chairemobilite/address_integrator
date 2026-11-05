use anyhow::Result;
use colored::*;
use csv::Writer;
use std::collections::HashMap;
use std::fs;

use crate::cli::street_validation::models::{AllParsedStreetsByDataSource, AllStreetsByDataSource};

/// Export street names to CSV files for analysis
pub fn export_to_csv(
    all_parsed_streets_by_data_source: &AllParsedStreetsByDataSource,
    all_streets_by_data_source: &AllStreetsByDataSource,
    municipality_code: i32,
) -> Result<()> {
    let tmp_dir = "tmp";
    fs::create_dir_all(tmp_dir)?;

    let pr_filename = format!(
        "{}/{}_streets_property_registry.csv",
        tmp_dir, municipality_code
    );
    let mut pr_writer = Writer::from_path(&pr_filename)?;
    pr_writer.write_record(["original_name", "normalized"])?;
    for parsed_street in all_parsed_streets_by_data_source
        .get("Property Registry")
        .unwrap_or(&HashMap::new())
        .values()
    {
        pr_writer.write_record([&parsed_street.original, &parsed_street.normalized])?;
    }
    pr_writer.flush()?;

    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;
    odonym_writer.write_record(["original_name", "normalized"])?;
    for parsed_street in all_parsed_streets_by_data_source
        .get("Quebec Odonyms")
        .unwrap_or(&HashMap::new())
        .values()
    {
        odonym_writer.write_record([&parsed_street.original, &parsed_street.normalized])?;
    }
    odonym_writer.flush()?;

    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;
    osm_writer.write_record(["original_name", "normalized"])?;
    for parsed_street in all_parsed_streets_by_data_source
        .get("OpenStreetMap")
        .unwrap_or(&HashMap::new())
        .values()
    {
        osm_writer.write_record([&parsed_street.original, &parsed_street.normalized])?;
    }
    osm_writer.flush()?;

    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;
    stat_can_oda_writer.write_record(["original_name", "normalized"])?;
    for parsed_street in all_parsed_streets_by_data_source
        .get("Statistics Canada ODA")
        .unwrap_or(&HashMap::new())
        .values()
    {
        stat_can_oda_writer.write_record([&parsed_street.original, &parsed_street.normalized])?;
    }
    stat_can_oda_writer.flush()?;

    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;
    dgeq_writer.write_record(["original_name", "normalized"])?;
    for parsed_street in all_parsed_streets_by_data_source
        .get("DGEQ")
        .unwrap_or(&HashMap::new())
        .values()
    {
        dgeq_writer.write_record([&parsed_street.original, &parsed_street.normalized])?;
    }
    dgeq_writer.flush()?;

    let rqa_filename = format!("{}/{}_streets_rqa.csv", tmp_dir, municipality_code);
    let mut rqa_writer = Writer::from_path(&rqa_filename)?;
    rqa_writer.write_record([
        "original_name",
        "normalized",
        "latitude",
        "longitude",
        "address_count",
    ])?;
    for (normalized, parsed_street) in all_parsed_streets_by_data_source
        .get("RQA")
        .unwrap_or(&HashMap::new())
    {
        // Get coordinate data from AllStreetsByDataSource
        let (lat_str, lng_str, count_str) =
            if let Some(rqa_street) = all_streets_by_data_source.rqa.get(normalized) {
                let lat = rqa_street
                    .latitude
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "".to_string());
                let lng = rqa_street
                    .longitude
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "".to_string());
                let count = rqa_street
                    .address_count
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "".to_string());
                (lat, lng, count)
            } else {
                ("".to_string(), "".to_string(), "".to_string())
            };

        rqa_writer.write_record([
            &parsed_street.original,
            &parsed_street.normalized,
            &lat_str,
            &lng_str,
            &count_str,
        ])?;
    }
    rqa_writer.flush()?;

    println!("   Exported data to CSV files:");
    println!("      • Property Registry: {}", pr_filename.cyan());
    println!("      • Quebec Odonyms: {}", odonym_filename.cyan());
    println!("      • OpenStreetMap: {}", osm_filename.cyan());
    println!(
        "      • Statistics Canada ODA: {}",
        stat_can_oda_filename.cyan()
    );
    println!("      • DGEQ: {}", dgeq_filename.cyan());
    println!("      • RQA (with lat/lng/count): {}", rqa_filename.cyan());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::dgeq::queries::DgeqStreet;
    use crate::db::openstreetmap::queries::OsmStreet;
    use crate::db::property_registry::queries::PropertyRegistryStreet;
    use crate::db::quebec_odonyms::queries::QuebecOdonymStreet;
    use crate::db::rqa::queries::RqaStreet;
    use crate::db::stat_can_oda::queries::StatCanOdaStreet;
    use shared::types::parsed_street::ParsedStreet;
    use std::collections::HashMap;
    use std::fs;
    use std::path::Path;

    fn create_test_parsed_street(original: &str, normalized: &str) -> ParsedStreet {
        ParsedStreet {
            municipality_code: 99999,
            original: original.to_string(),
            corrected: original.to_string(),
            normalized: normalized.to_string(),
            generic: Some("rue".to_string()),
            generic_normalized: Some("rue".to_string()),
            specific: Some("test".to_string()),
            specific_normalized: Some("test".to_string()),
            determinant: None,
            determinant_normalized: None,
            orientation: None,
            orientation_normalized: None,
            discriminator: None,
            discriminator_normalized: None,
            number: None,
            number_suffix: None,
        }
    }

    fn create_test_all_parsed_streets() -> AllParsedStreetsByDataSource {
        let mut all_parsed = HashMap::new();

        // Property Registry
        let mut pr_streets = HashMap::new();
        pr_streets.insert(
            "rue test".to_string(),
            create_test_parsed_street("Rue Test", "rue test"),
        );
        pr_streets.insert(
            "avenue main".to_string(),
            create_test_parsed_street("Avenue Main", "avenue main"),
        );
        all_parsed.insert("Property Registry".to_string(), pr_streets);

        // Quebec Odonyms
        let mut qo_streets = HashMap::new();
        qo_streets.insert(
            "boulevard laurier".to_string(),
            create_test_parsed_street("Boulevard Laurier", "boulevard laurier"),
        );
        all_parsed.insert("Quebec Odonyms".to_string(), qo_streets);

        // OpenStreetMap
        let mut osm_streets = HashMap::new();
        osm_streets.insert(
            "rue saint jean".to_string(),
            create_test_parsed_street("Rue Saint-Jean", "rue saint jean"),
        );
        all_parsed.insert("OpenStreetMap".to_string(), osm_streets);

        // Statistics Canada ODA
        let mut oda_streets = HashMap::new();
        oda_streets.insert(
            "chemin sainte foy".to_string(),
            create_test_parsed_street("Chemin Sainte-Foy", "chemin sainte foy"),
        );
        all_parsed.insert("Statistics Canada ODA".to_string(), oda_streets);

        // DGEQ
        let mut dgeq_streets = HashMap::new();
        dgeq_streets.insert(
            "route 138".to_string(),
            create_test_parsed_street("Route 138", "route 138"),
        );
        all_parsed.insert("DGEQ".to_string(), dgeq_streets);

        // RQA
        let mut rqa_streets = HashMap::new();
        rqa_streets.insert(
            "rue sherbrooke".to_string(),
            create_test_parsed_street("Rue Sherbrooke", "rue sherbrooke"),
        );
        all_parsed.insert("RQA".to_string(), rqa_streets);

        all_parsed
    }

    fn create_test_all_streets() -> AllStreetsByDataSource {
        AllStreetsByDataSource {
            property_registry: {
                let mut pr = HashMap::new();
                pr.insert(
                    "rue test".to_string(),
                    PropertyRegistryStreet {
                        municipality_code: 99999,
                        street_name: "rue test".to_string(),
                        id_provincs: Some(vec!["PROV123".to_string()]),
                    },
                );
                pr
            },
            quebec_odonyms: {
                let mut qo = HashMap::new();
                qo.insert(
                    "boulevard laurier".to_string(),
                    QuebecOdonymStreet {
                        municipality_code: 99999,
                        street_name: "boulevard laurier".to_string(),
                    },
                );
                qo
            },
            openstreetmap: {
                let mut osm = HashMap::new();
                osm.insert(
                    "rue saint jean".to_string(),
                    OsmStreet {
                        municipality_code: 99999,
                        street_name: "rue saint jean".to_string(),
                        alt_names: vec![],
                        osm_ids: Some(vec!["123".to_string()]),
                    },
                );
                osm
            },
            stat_can_oda: {
                let mut oda = HashMap::new();
                oda.insert(
                    "chemin sainte foy".to_string(),
                    StatCanOdaStreet {
                        municipality_code: 99999,
                        street_name: "chemin sainte foy".to_string(),
                        address_ids: Some(vec![101, 102]),
                    },
                );
                oda
            },
            dgeq: {
                let mut dgeq = HashMap::new();
                dgeq.insert(
                    "route 138".to_string(),
                    DgeqStreet {
                        municipality_code: 99999,
                        street_name: "route 138".to_string(),
                        dgeq_odonym_no_sequence: 123,
                        address_count: Some(45),
                    },
                );
                dgeq
            },
            rqrr: HashMap::new(),
            rqa: {
                let mut aq = HashMap::new();
                aq.insert(
                    "rue sherbrooke".to_string(),
                    RqaStreet {
                        municipality_code: 99999,
                        street_name: "rue sherbrooke".to_string(),
                        address_ids: Some(vec!["RTES123".to_string()]),
                        address_count: Some(150),
                        latitude: Some(45.5017),
                        longitude: Some(-73.5673),
                    },
                );
                aq
            },
        }
    }

    fn cleanup_test_files(municipality_code: i32) {
        let files = vec![
            format!("tmp/{}_streets_property_registry.csv", municipality_code),
            format!("tmp/{}_streets_quebec_odonyms.csv", municipality_code),
            format!("tmp/{}_streets_osm.csv", municipality_code),
            format!("tmp/{}_streets_stat_can_oda.csv", municipality_code),
            format!("tmp/{}_streets_dgeq.csv", municipality_code),
            format!("tmp/{}_streets_rqa.csv", municipality_code),
        ];

        for file in files {
            let _ = fs::remove_file(&file);
        }
    }

    fn read_csv_content(file_path: &str) -> Result<Vec<Vec<String>>> {
        let mut reader = csv::Reader::from_path(file_path)?;
        let mut records = Vec::new();

        // Get headers
        let headers: Vec<String> = reader.headers()?.iter().map(|h| h.to_string()).collect();
        records.push(headers);

        // Get data rows
        for result in reader.records() {
            let record = result?;
            let row: Vec<String> = record.iter().map(|field| field.to_string()).collect();
            records.push(row);
        }

        Ok(records)
    }

    #[test]
    fn test_export_to_csv_creates_all_files() {
        let municipality_code = 99999; // Use test municipality code
        let all_parsed = create_test_all_parsed_streets();
        let all_streets = create_test_all_streets();

        // Clean up any existing test files
        cleanup_test_files(municipality_code);

        // Run export
        let result = export_to_csv(&all_parsed, &all_streets, municipality_code);
        assert!(result.is_ok(), "Export should succeed");

        // Verify all files were created
        let expected_files = vec![
            format!("tmp/{}_streets_property_registry.csv", municipality_code),
            format!("tmp/{}_streets_quebec_odonyms.csv", municipality_code),
            format!("tmp/{}_streets_osm.csv", municipality_code),
            format!("tmp/{}_streets_stat_can_oda.csv", municipality_code),
            format!("tmp/{}_streets_dgeq.csv", municipality_code),
            format!("tmp/{}_streets_rqa.csv", municipality_code),
        ];

        for file in &expected_files {
            assert!(
                Path::new(file).exists(),
                "File {} should exist after export",
                file
            );
        }

        // Clean up
        cleanup_test_files(municipality_code);
    }

    #[test]
    fn test_csv_file_headers() {
        let municipality_code = 99998;
        let all_parsed = create_test_all_parsed_streets();
        let all_streets = create_test_all_streets();

        cleanup_test_files(municipality_code);

        let result = export_to_csv(&all_parsed, &all_streets, municipality_code);
        assert!(result.is_ok());

        // Test Property Registry headers
        let pr_content = read_csv_content(&format!(
            "tmp/{}_streets_property_registry.csv",
            municipality_code
        ))
        .expect("Should read PR CSV");
        assert_eq!(pr_content[0], vec!["original_name", "normalized"]);

        // Test Quebec Odonyms headers
        let qo_content = read_csv_content(&format!(
            "tmp/{}_streets_quebec_odonyms.csv",
            municipality_code
        ))
        .expect("Should read QO CSV");
        assert_eq!(qo_content[0], vec!["original_name", "normalized"]);

        // Test RQA headers (should include lat/lng/count)
        let rqa_content = read_csv_content(&format!("tmp/{}_streets_rqa.csv", municipality_code))
            .expect("Should read RQA CSV");
        assert_eq!(
            rqa_content[0],
            vec![
                "original_name",
                "normalized",
                "latitude",
                "longitude",
                "address_count"
            ]
        );

        cleanup_test_files(municipality_code);
    }

    #[test]
    fn test_csv_file_content() {
        let municipality_code = 99997;
        let all_parsed = create_test_all_parsed_streets();
        let all_streets = create_test_all_streets();

        cleanup_test_files(municipality_code);

        let result = export_to_csv(&all_parsed, &all_streets, municipality_code);
        assert!(result.is_ok());

        // Test Property Registry content
        let pr_content = read_csv_content(&format!(
            "tmp/{}_streets_property_registry.csv",
            municipality_code
        ))
        .expect("Should read PR CSV");
        assert!(pr_content.len() >= 2); // Headers + at least 1 data row

        // Should contain our test data
        let has_test_street = pr_content
            .iter()
            .any(|row| row.len() >= 2 && row[0] == "Rue Test" && row[1] == "rue test");
        assert!(has_test_street, "Should contain test street data");

        // Test RQA content with coordinates
        let rqa_content = read_csv_content(&format!("tmp/{}_streets_rqa.csv", municipality_code))
            .expect("Should read RQA CSV");
        assert!(rqa_content.len() >= 2); // Headers + at least 1 data row

        // Should contain coordinates and address count
        let has_sherbrooke = rqa_content.iter().any(|row| {
            row.len() >= 5
                && row[0] == "Rue Sherbrooke"
                && row[1] == "rue sherbrooke"
                && row[2] == "45.5017"
                && row[3] == "-73.5673"
                && row[4] == "150"
        });
        assert!(
            has_sherbrooke,
            "Should contain Sherbrooke street with coordinates and count"
        );

        cleanup_test_files(municipality_code);
    }

    #[test]
    fn test_export_with_empty_data_sources() {
        let municipality_code = 99996;
        let all_parsed = HashMap::new(); // Empty data
        let all_streets = AllStreetsByDataSource {
            property_registry: HashMap::new(),
            quebec_odonyms: HashMap::new(),
            openstreetmap: HashMap::new(),
            stat_can_oda: HashMap::new(),
            dgeq: HashMap::new(),
            rqa: HashMap::new(),
            rqrr: HashMap::new(),
        };

        cleanup_test_files(municipality_code);

        let result = export_to_csv(&all_parsed, &all_streets, municipality_code);
        assert!(result.is_ok(), "Export should succeed even with empty data");

        // Files should still be created with headers only
        let pr_content = read_csv_content(&format!(
            "tmp/{}_streets_property_registry.csv",
            municipality_code
        ))
        .expect("Should read PR CSV");
        assert_eq!(pr_content.len(), 1); // Only headers, no data
        assert_eq!(pr_content[0], vec!["original_name", "normalized"]);

        cleanup_test_files(municipality_code);
    }

    #[test]
    fn test_missing_coordinate_data_in_aq() {
        let municipality_code = 99995;

        // Create parsed streets with RQA data
        let mut all_parsed = HashMap::new();
        let mut rqa_streets = HashMap::new();
        rqa_streets.insert(
            "rue without coords".to_string(),
            create_test_parsed_street("Rue Without Coords", "rue without coords"),
        );
        all_parsed.insert("RQA".to_string(), rqa_streets);

        // Create AllStreetsByDataSource without the corresponding RQA street data
        let all_streets = AllStreetsByDataSource {
            property_registry: HashMap::new(),
            quebec_odonyms: HashMap::new(),
            openstreetmap: HashMap::new(),
            stat_can_oda: HashMap::new(),
            dgeq: HashMap::new(),
            rqa: HashMap::new(), // Empty - no coordinate data
            rqrr: HashMap::new(),
        };

        cleanup_test_files(municipality_code);

        let result = export_to_csv(&all_parsed, &all_streets, municipality_code);
        assert!(result.is_ok());

        // Check that missing coordinate data results in empty strings
        let rqa_content = read_csv_content(&format!("tmp/{}_streets_rqa.csv", municipality_code))
            .expect("Should read RQA CSV");

        assert!(rqa_content.len() >= 2);
        let data_row = &rqa_content[1];
        assert_eq!(data_row[0], "Rue Without Coords");
        assert_eq!(data_row[1], "rue without coords");
        assert_eq!(data_row[2], ""); // Empty latitude
        assert_eq!(data_row[3], ""); // Empty longitude
        assert_eq!(data_row[4], ""); // Empty address count

        cleanup_test_files(municipality_code);
    }
}
