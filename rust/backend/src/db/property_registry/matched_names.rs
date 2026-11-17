//! Property registry names counting for each street, the same as in the street validation: the property
//! registry has only addresses, so its units follow the names matched there (see `pr_name_matching`)

use anyhow::Result;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

use super::connection::get_full_pr_street_names_view;
use crate::cli::street_validation::pr_name_matching::pr_match_key;
use crate::db::combined::connection::get_full_combined_streets_table;
use crate::db::get_shared_pool;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::utils::street_names::parse_street;

/// Property registry names of the municipality by street key (see `street_key`): each name counts for
/// its own key and for the key of the combined streets having it as `pr_name`, with and without their
/// discriminator (e.g. `Chemin PATTON` for `chemin patton` and `chemin des patton`), and for the key of their
/// RQA name, which can have a discriminator the combined street does not have (e.g. `Chemin du GROS-CAP` for
/// `chemin du gros-cap (l'etang-du-nord)`, the RQA name of the combined street `chemin du gros-cap`). A name also
/// counts for the only combined street with the same matching key (see `pr_match_key`), e.g.
/// `AVENUE 13e` and `13E AVENUE` both for `13e avenue`.
pub async fn get_pr_names_by_key(municipality_code: i32) -> Result<HashMap<String, Vec<String>>> {
    let pool = get_shared_pool().await;
    let mut by_key: HashMap<String, Vec<String>> = HashMap::new();
    let mut add = |key: String, name: String| {
        let names = by_key.entry(key).or_default();
        if !names.contains(&name) {
            names.push(name);
        }
    };
    let pr_names: Vec<String> = sqlx::query(&format!(
        "SELECT street_name FROM {} WHERE municipality_code = $1",
        get_full_pr_street_names_view()
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?
    .iter()
    .map(|row| row.get(0))
    .collect();
    for name in &pr_names {
        add(street_key(name, municipality_code), name.clone());
    }

    // Combined streets by name without discriminator (base), to add a property registry name to the
    // base and to each of its sections
    let mut normalized_by_base: HashMap<String, Vec<String>> = HashMap::new();
    for row in sqlx::query(&format!(
        "SELECT normalized, pr_name, rqa_name FROM {} WHERE municipality_code = $1",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?
    {
        let (normalized, pr_name): (String, Option<String>) = (row.get(0), row.get(1));
        let rqa_name: Option<String> = row.get(2);
        let base = normalized
            .split(" (")
            .next()
            .unwrap_or(&normalized)
            .to_string();
        if let Some(name) = pr_name {
            if let Some(rqa_name) = rqa_name {
                add(street_key(&rqa_name, municipality_code), name.clone());
            }
            add(base.clone(), name.clone());
            if base != normalized {
                add(normalized.clone(), name);
            }
        }
        normalized_by_base.entry(base).or_default().push(normalized);
    }

    let mut bases_by_match_key: HashMap<String, HashSet<&String>> = HashMap::new();
    for base in normalized_by_base.keys() {
        if let Ok(parsed) = parse_street(base, municipality_code) {
            bases_by_match_key
                .entry(pr_match_key(&parsed))
                .or_default()
                .insert(base);
        }
    }
    for name in &pr_names {
        let Ok(parsed) = parse_street(name, municipality_code) else {
            continue;
        };
        let Some(bases) = bases_by_match_key.get(&pr_match_key(&parsed)) else {
            continue;
        };
        if let [base] = bases.iter().collect::<Vec<_>>().as_slice() {
            add((**base).clone(), name.clone());
            for normalized in &normalized_by_base[**base] {
                add(normalized.clone(), name.clone());
            }
        }
    }
    Ok(by_key)
}
