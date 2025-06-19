use anyhow::Result;
use colored::*;
use csv::Writer;
use std::fs;

use crate::cli::street_validation::models::AllStreetNames;
use crate::cli::street_validation::utils::normalization::normalize_street_name;

/// Export street names to CSV files for analysis
pub fn export_to_csv(street_data: &AllStreetNames, municipality_code: i32) -> Result<()> {
    let tmp_dir = "tmp";
    fs::create_dir_all(tmp_dir)?;

    let pr_filename = format!(
        "{}/{}_streets_property_registry.csv",
        tmp_dir, municipality_code
    );
    let mut pr_writer = Writer::from_path(&pr_filename)?;
    pr_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.property_registry {
        pr_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    pr_writer.flush()?;

    let odonym_filename = format!(
        "{}/{}_streets_quebec_odonyms.csv",
        tmp_dir, municipality_code
    );
    let mut odonym_writer = Writer::from_path(&odonym_filename)?;
    odonym_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.quebec_odonyms {
        odonym_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    odonym_writer.flush()?;

    let osm_filename = format!("{}/{}_streets_osm.csv", tmp_dir, municipality_code);
    let mut osm_writer = Writer::from_path(&osm_filename)?;
    osm_writer.write_record(&["original_name", "normalized_name", "alt_names"])?;
    for street in &street_data.openstreetmap {
        osm_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
            &street.alt_names.join("; "),
        ])?;
    }
    osm_writer.flush()?;

    let stat_can_oda_filename =
        format!("{}/{}_streets_stat_can_oda.csv", tmp_dir, municipality_code);
    let mut stat_can_oda_writer = Writer::from_path(&stat_can_oda_filename)?;
    stat_can_oda_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.stat_can_oda {
        stat_can_oda_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    stat_can_oda_writer.flush()?;

    let dgeq_filename = format!("{}/{}_streets_dgeq.csv", tmp_dir, municipality_code);
    let mut dgeq_writer = Writer::from_path(&dgeq_filename)?;
    dgeq_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.dgeq {
        dgeq_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
    }
    dgeq_writer.flush()?;

    let aq_filename = format!(
        "{}/{}_streets_adresses_quebec.csv",
        tmp_dir, municipality_code
    );
    let mut aq_writer = Writer::from_path(&aq_filename)?;
    aq_writer.write_record(&["original_name", "normalized_name"])?;
    for street in &street_data.adresses_quebec {
        aq_writer.write_record(&[
            &street.street_name,
            &normalize_street_name(&street.street_name),
        ])?;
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
