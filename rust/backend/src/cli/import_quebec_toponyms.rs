//! Import of the desofficialized toponyms of the Commission de toponymie (Données Québec CSV
//! « Toponymes désofficialisés »): the table is replaced by the content of the file.

use anyhow::Result;
use serde::Deserialize;
use std::io::Read;

use crate::db::get_shared_pool;
use crate::db::quebec_toponyms::connection::get_full_desofficialized_table;

/// Row of the desofficialized toponyms CSV file (only the imported columns)
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DesofficializedToponymCsvRecord {
    #[serde(rename = "Identifiant")]
    pub original_id: i32,
    #[serde(rename = "Ancien_nom_officiel")]
    pub former_official_name: String,
    #[serde(rename = "Identifiant_du_nom_officiel")]
    pub official_name_id: Option<i32>,
    #[serde(rename = "Nom_officiel")]
    pub official_name: Option<String>,
    #[serde(rename = "Type_entite")]
    pub entity_type: Option<String>,
    #[serde(rename = "Latitude")]
    pub latitude: Option<f64>,
    #[serde(rename = "Longitude")]
    pub longitude: Option<f64>,
    /// Municipality code, with leading zeros (e.g. « 01023 »)
    #[serde(rename = "Code_geographique")]
    pub code_int: Option<i32>,
    #[serde(rename = "Municipalite")]
    pub municipality: Option<String>,
    #[serde(rename = "Designation")]
    pub designation: Option<String>,
    /// Date as YYYY-MM-DD
    #[serde(rename = "Date_decision")]
    pub decision_date: Option<String>,
}

/// Parse the desofficialized toponyms CSV file, empty values being `None`
pub fn parse_records<R: Read>(reader: R) -> Result<Vec<DesofficializedToponymCsvRecord>> {
    Ok(csv::Reader::from_reader(reader)
        .deserialize()
        .collect::<Result<Vec<_>, _>>()?)
}

/// Replace the desofficialized toponyms table by the records
/// Returns the number of records inserted
pub async fn replace_desofficialized_toponyms(
    records: &[DesofficializedToponymCsvRecord],
) -> Result<u64> {
    let mut tx = get_shared_pool(None).await.begin().await?;
    let table = get_full_desofficialized_table();
    sqlx::query(&format!("TRUNCATE {table} RESTART IDENTITY"))
        .execute(&mut *tx)
        .await?;
    let column = |get: fn(&DesofficializedToponymCsvRecord) -> Option<String>| {
        records.iter().map(get).collect::<Vec<_>>()
    };
    let result = sqlx::query(&format!(
        r#"
        INSERT INTO {table} (original_id, former_official_name, official_name_id, official_name,
            entity_type, latitude, longitude, code_int, municipality, designation, decision_date)
        SELECT * FROM unnest($1::int[], $2::text[], $3::int[], $4::text[], $5::text[], $6::float8[],
            $7::float8[], $8::int[], $9::text[], $10::text[], $11::date[])
        "#
    ))
    .bind(records.iter().map(|r| r.original_id).collect::<Vec<_>>())
    .bind(column(|r| Some(r.former_official_name.clone())))
    .bind(
        records
            .iter()
            .map(|r| r.official_name_id)
            .collect::<Vec<_>>(),
    )
    .bind(column(|r| r.official_name.clone()))
    .bind(column(|r| r.entity_type.clone()))
    .bind(records.iter().map(|r| r.latitude).collect::<Vec<_>>())
    .bind(records.iter().map(|r| r.longitude).collect::<Vec<_>>())
    .bind(records.iter().map(|r| r.code_int).collect::<Vec<_>>())
    .bind(column(|r| r.municipality.clone()))
    .bind(column(|r| r.designation.clone()))
    .bind(column(|r| r.decision_date.clone()))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "Identifiant,Ancien_nom_officiel,Identifiant_du_nom_officiel,Nom_officiel,Type_entite,Latitude,Longitude,Feuillet_cartographique,Code_geographique,Municipalite,Designation,Date_decision,IDE,Origine_linguistique,Partie_specifique,Partie_generique,Sexe";

    #[test]
    fn test_parse_records() {
        let cases = [
            (
                "former municipality",
                r#"177379,"L'Île-du-Havre-Aubert",372163,"Les Îles-de-la-Madeleine",Municipalité,47.375438,-61.870302,11N04,01023,Les Îles-de-la-Madeleine,Municipalité,2002-01-24,0d0a,Français,L'Île-du-Havre-Aubert,,"#,
                DesofficializedToponymCsvRecord {
                    original_id: 177379,
                    former_official_name: "L'Île-du-Havre-Aubert".to_string(),
                    official_name_id: Some(372163),
                    official_name: Some("Les Îles-de-la-Madeleine".to_string()),
                    entity_type: Some("Municipalité".to_string()),
                    latitude: Some(47.375438),
                    longitude: Some(-61.870302),
                    code_int: Some(1023),
                    municipality: Some("Les Îles-de-la-Madeleine".to_string()),
                    designation: Some("Municipalité".to_string()),
                    decision_date: Some("2002-01-24".to_string()),
                },
            ),
            (
                "without official name",
                r#"29770,"Îles-de-la-Madeleine",,,Division de recensement,47.400000,-61.783333,11N05,01023,Les Îles-de-la-Madeleine,Municipalité,1994-08-19,695,Français,,,"#,
                DesofficializedToponymCsvRecord {
                    original_id: 29770,
                    former_official_name: "Îles-de-la-Madeleine".to_string(),
                    official_name_id: None,
                    official_name: None,
                    entity_type: Some("Division de recensement".to_string()),
                    latitude: Some(47.4),
                    longitude: Some(-61.783333),
                    code_int: Some(1023),
                    municipality: Some("Les Îles-de-la-Madeleine".to_string()),
                    designation: Some("Municipalité".to_string()),
                    decision_date: Some("1994-08-19".to_string()),
                },
            ),
        ];
        for (name, row, expected) in cases {
            let records = parse_records(format!("{HEADER}\n{row}\n").as_bytes()).unwrap();
            assert_eq!(records, vec![expected], "{name}");
        }
    }
}
