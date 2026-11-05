use anyhow::Result;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::get_shared_pool;
use crate::db::quebec_odonyms::connection::{
    get_full_desofficialized_table, get_full_official_table,
};
use crate::utils::street_names::parse_street;

/// Street name built from the odonym parts, in the same order as the validator's Quebec odonyms
/// ("Boulevard Bourassa", "Rue de l'Église")
const ODONYM_STREET_NAME_SQL: &str =
    "REPLACE(TRIM(CONCAT(COALESCE({t}.generic_part, ''), ' ', COALESCE({t}.specific_part, ''))), ''' ', '''')";

/// (id, corrected name) of the combined streets, by (municipality code, normalized name)
type CombinedStreetsByKey = HashMap<(i32, String), Vec<(i32, Option<String>)>>;

/// Print, as CSV on stdout, the combined streets whose normalized name matches a desofficialized
/// odonym of the same municipality, with the official name that replaced it. These streets were
/// probably renamed and should be reviewed with the street validator (replace or add alternate).
pub async fn run_qo_renamed_streets_report() -> Result<()> {
    let pool = get_shared_pool(None).await;

    let combined_rows = sqlx::query(&format!(
        "SELECT id, municipality_code, corrected, normalized FROM {} \
         WHERE NOT is_ignored AND municipality_code IS NOT NULL",
        get_full_combined_streets_table()
    ))
    .fetch_all(&pool)
    .await?;
    let mut combined_by_key: CombinedStreetsByKey = HashMap::new();
    for row in &combined_rows {
        combined_by_key
            .entry((row.get("municipality_code"), row.get("normalized")))
            .or_default()
            .push((row.get("id"), row.get("corrected")));
    }

    let desofficialized_rows = sqlx::query(&format!(
        "SELECT d.code_int, d.original_id, d.official_name_id, d.decision_date::text AS decision_date, \
             {former} AS former_name, {new} AS new_name \
         FROM {desofficialized} d LEFT JOIN {official} o ON o.id = d.official_name_id \
         WHERE d.code_int IS NOT NULL",
        former = ODONYM_STREET_NAME_SQL.replace("{t}", "d"),
        new = ODONYM_STREET_NAME_SQL.replace("{t}", "o"),
        desofficialized = get_full_desofficialized_table(),
        official = get_full_official_table()
    ))
    .fetch_all(&pool)
    .await?;

    // A desofficialized name can still be official elsewhere in the municipality (ex: merged
    // municipalities, name reused later): those streets were not renamed
    let official_rows = sqlx::query(&format!(
        "SELECT code_int, {name} AS name FROM {official} o \
         WHERE code_int = ANY($1)",
        name = ODONYM_STREET_NAME_SQL.replace("{t}", "o"),
        official = get_full_official_table()
    ))
    .bind(
        combined_by_key
            .keys()
            .map(|(code, _)| *code)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>(),
    )
    .fetch_all(&pool)
    .await?;
    let still_official: HashSet<(i32, String)> = official_rows
        .iter()
        .filter_map(|row| {
            let code: i32 = row.get("code_int");
            parse_street(&row.get::<String, _>("name"), code)
                .ok()
                .map(|parsed| (code, parsed.normalized))
        })
        .collect();

    let mut writer = csv::Writer::from_writer(std::io::stdout());
    writer.write_record([
        "municipality_code",
        "combined_street_id",
        "combined_street_name",
        "former_official_name",
        "former_odonym_id",
        "new_official_name",
        "new_odonym_id",
        "new_name_in_combined",
        "decision_date",
    ])?;
    for row in &desofficialized_rows {
        let municipality_code: i32 = row.get("code_int");
        let former_name: String = row.get("former_name");
        let Ok(former) = parse_street(&former_name, municipality_code) else {
            continue;
        };
        let key = (municipality_code, former.normalized.clone());
        if still_official.contains(&key) {
            continue;
        }
        let Some(streets) = combined_by_key.get(&key) else {
            continue;
        };
        let new_name: Option<String> = row.get("new_name");
        let new_normalized = new_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .and_then(|name| parse_street(name, municipality_code).ok())
            .map(|parsed| parsed.normalized);
        // Same normalized name: only the designation or the case changed, nothing to rename
        if new_normalized.as_deref() == Some(former.normalized.as_str()) {
            continue;
        }
        let new_name_in_combined = new_normalized
            .map(|normalized| combined_by_key.contains_key(&(municipality_code, normalized)));
        for (street_id, corrected) in streets {
            writer.write_record([
                municipality_code.to_string(),
                street_id.to_string(),
                corrected.clone().unwrap_or_default(),
                former_name.clone(),
                row.get::<Option<i32>, _>("original_id")
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                new_name.clone().unwrap_or_default(),
                row.get::<Option<i32>, _>("official_name_id")
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                new_name_in_combined
                    .map(|found| found.to_string())
                    .unwrap_or_default(),
                row.get::<Option<String>, _>("decision_date")
                    .unwrap_or_default(),
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}
