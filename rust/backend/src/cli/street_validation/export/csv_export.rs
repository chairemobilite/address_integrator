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
    pr_writer.write_record(&["original_name", "normalized"])?;
    for (_, parsed_street) in all_parsed_streets_by_data_source
        .get("Property Registry")
        .unwrap_or(&HashMap::new())
    {
        pr_writer.write_record(&[&parsed_street.original, &parsed_street.normalized])?;
    }
    pr_writer.flush()?;

    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;
    odonym_writer.write_record(&["original_name", "normalized"])?;
    for (_, parsed_street) in all_parsed_streets_by_data_source
        .get("Quebec Odonyms")
        .unwrap_or(&HashMap::new())
    {
        odonym_writer.write_record(&[&parsed_street.original, &parsed_street.normalized])?;
    }
    odonym_writer.flush()?;

    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;
    osm_writer.write_record(&["original_name", "normalized"])?;
    for (_, parsed_street) in all_parsed_streets_by_data_source
        .get("OpenStreetMap")
        .unwrap_or(&HashMap::new())
    {
        osm_writer.write_record(&[&parsed_street.original, &parsed_street.normalized])?;
    }
    osm_writer.flush()?;

    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;
    stat_can_oda_writer.write_record(&["original_name", "normalized"])?;
    for (_, parsed_street) in all_parsed_streets_by_data_source
        .get("Statistics Canada ODA")
        .unwrap_or(&HashMap::new())
    {
        stat_can_oda_writer.write_record(&[&parsed_street.original, &parsed_street.normalized])?;
    }
    stat_can_oda_writer.flush()?;

    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;
    dgeq_writer.write_record(&["original_name", "normalized"])?;
    for (_, parsed_street) in all_parsed_streets_by_data_source
        .get("DGEQ")
        .unwrap_or(&HashMap::new())
    {
        dgeq_writer.write_record(&[&parsed_street.original, &parsed_street.normalized])?;
    }
    dgeq_writer.flush()?;

    let aq_filename = format!(
        "{}/{}_streets_adresses_quebec.csv",
        tmp_dir, municipality_code
    );
    let mut aq_writer = Writer::from_path(&aq_filename)?;
    aq_writer.write_record(&[
        "original_name",
        "normalized",
        "latitude",
        "longitude",
        "address_count",
    ])?;
    for (normalized, parsed_street) in all_parsed_streets_by_data_source
        .get("AQ Geo Routes")
        .unwrap_or(&HashMap::new())
    {
        // Get coordinate data from AllStreetsByDataSource
        let (lat_str, lng_str, count_str) =
            if let Some(aq_street) = all_streets_by_data_source.aq_geo_routes.get(normalized) {
                let lat = aq_street
                    .latitude
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "".to_string());
                let lng = aq_street
                    .longitude
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "".to_string());
                let count = aq_street
                    .address_count
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "".to_string());
                (lat, lng, count)
            } else {
                ("".to_string(), "".to_string(), "".to_string())
            };

        aq_writer.write_record(&[
            &parsed_street.original,
            &parsed_street.normalized,
            &lat_str,
            &lng_str,
            &count_str,
        ])?;
    }
    aq_writer.flush()?;

    println!("   Exported data to CSV files:");
    println!("      • Property Registry: {}", pr_filename.cyan());
    println!("      • Quebec Odonyms: {}", odonym_filename.cyan());
    println!("      • OpenStreetMap: {}", osm_filename.cyan());
    println!(
        "      • Statistics Canada ODA: {}",
        stat_can_oda_filename.cyan()
    );
    println!("      • DGEQ: {}", dgeq_filename.cyan());
    println!(
        "      • Adresses Quebec (with lat/lng/count): {}",
        aq_filename.cyan()
    );

    Ok(())
}
