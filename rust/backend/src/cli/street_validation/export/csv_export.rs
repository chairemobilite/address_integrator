use anyhow::Result;
use colored::*;
use csv::Writer;
use std::fs;

use crate::cli::street_validation::models::AllParsedStreetNamesByDataSource;

/// Export street names to CSV files for analysis
pub fn export_to_csv(
    all_street_names_by_data_source: &AllParsedStreetNamesByDataSource,
    municipality_code: i32,
) -> Result<()> {
    let tmp_dir = "tmp";
    fs::create_dir_all(tmp_dir)?;

    let pr_filename = format!(
        "{}/{}_streets_property_registry.csv",
        tmp_dir, municipality_code
    );
    let mut pr_writer = Writer::from_path(&pr_filename)?;
    pr_writer.write_record(&["original_name", "normalized_name"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("property_registry")
        .unwrap_or(&std::collections::HashMap::new())
    {
        pr_writer.write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    pr_writer.flush()?;

    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;
    odonym_writer.write_record(&["original_name", "normalized_name"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("quebec_odonyms")
        .unwrap_or(&std::collections::HashMap::new())
    {
        odonym_writer
            .write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    odonym_writer.flush()?;

    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;
    osm_writer.write_record(&["original_name", "normalized_name", "alt_names"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("openstreetmap")
        .unwrap_or(&std::collections::HashMap::new())
    {
        osm_writer.write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    osm_writer.flush()?;

    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;
    stat_can_oda_writer.write_record(&["original_name", "normalized_name"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("stat_can_oda")
        .unwrap_or(&std::collections::HashMap::new())
    {
        stat_can_oda_writer
            .write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    stat_can_oda_writer.flush()?;

    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;
    dgeq_writer.write_record(&["original_name", "normalized_name"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("dgeq")
        .unwrap_or(&std::collections::HashMap::new())
    {
        dgeq_writer
            .write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    dgeq_writer.flush()?;

    let aq_filename = format!(
        "{}/{}_streets_adresses_quebec.csv",
        tmp_dir, municipality_code
    );
    let mut aq_writer = Writer::from_path(&aq_filename)?;
    aq_writer.write_record(&["original_name", "normalized_name"])?;
    for (_, parsed_street_name) in all_street_names_by_data_source
        .get("aq_geo_routes")
        .unwrap_or(&std::collections::HashMap::new())
    {
        aq_writer.write_record(&[&parsed_street_name.original, &parsed_street_name.normalized])?;
    }
    aq_writer.flush()?;

    println!("   {} Exported data to CSV files:", "💾".green());
    println!("      • Property Registry: {}", pr_filename.cyan());
    println!("      • Quebec Odonyms: {}", odonym_filename.cyan());
    println!("      • OpenStreetMap: {}", osm_filename.cyan());
    println!(
        "      • Statistics Canada ODA: {}",
        stat_can_oda_filename.cyan()
    );
    println!("      • DGEQ: {}", dgeq_filename.cyan());
    println!("      • Adresses Quebec: {}", aq_filename.cyan());

    Ok(())
}
