//! Completeness of the combined streets: a combined street is a final object (view
//! `combined_streets_final`) when it is complete, see `is_complete`.

use anyhow::Result;
use sqlx::Row;
use std::collections::HashSet;

use crate::db::combined::connection::{
    get_full_combined_street_source_links_table, get_full_combined_streets_table,
};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::get_full_streets_table as get_full_osm_streets_table;
use crate::db::rqrr::ignored_differences::get_accepted_street_keys;
use crate::db::rqrr::osm_endpoint_gaps::street_key;
use crate::db::rqrr::osm_mismatch_reason::StreetSource;
use crate::db::rqrr::osm_mismatches::get_osm_mismatched_keys;

/// Source presence and status of a combined street
#[derive(Debug, Clone, Copy, Default)]
pub struct Completeness {
    pub is_in_rqrr: bool,
    pub is_in_osm: bool,
    pub is_ignored: bool,
    pub is_errored: bool,
    /// A RQRR road segment or an OSM street of this name differs from the other source
    pub osm_mismatched: bool,
    /// Its absence from the RQRR is accepted: the differences of all its OSM streets with the RQRR are (see
    /// `get_accepted_street_keys`)
    pub is_rqrr_absence_accepted: bool,
    /// Its absence from OSM is accepted: the differences of all its RQRR road segments with OSM are (see
    /// `get_accepted_street_keys`)
    pub is_osm_absence_accepted: bool,
}

/// Whether the combined street is complete: in RQRR and OpenStreetMap, or in one of them with its absence
/// from the other accepted, not ignored nor errored, without difference between RQRR and OSM. The property
/// registry is not required: it names few of the streets of some municipalities.
pub fn is_complete(c: Completeness) -> bool {
    (c.is_in_rqrr || c.is_rqrr_absence_accepted)
        && (c.is_in_osm || c.is_osm_absence_accepted)
        && !c.is_ignored
        && !c.is_errored
        && !c.osm_mismatched
}

/// Ids of the sections of the municipality whose linked OSM streets all have the section name, with
/// its discriminator, in `official_name`, or in the `official_name` of a side for a street with another
/// discriminator on each side (see `street_key`). A section without linked OSM street is not returned.
async fn with_osm_official_names(municipality_code: i32) -> Result<HashSet<i32>> {
    let rows = sqlx::query(&format!(
        "SELECT c.id, c.corrected, \
             ARRAY[s.official_name, s.official_name_left, s.official_name_right] AS official_names FROM {links} l \
         JOIN {streets} c ON c.id = l.combined_street_id \
         JOIN {osm} s ON s.osm_id = l.source_id \
         WHERE c.municipality_code = $1 AND l.source = 'osm_street'",
        links = get_full_combined_street_source_links_table(),
        streets = get_full_combined_streets_table(),
        osm = get_full_osm_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    let (mut with_official_names, mut without) = (HashSet::new(), HashSet::new());
    for row in rows {
        let id: i32 = row.get("id");
        let (corrected, official_names): (Option<String>, Vec<Option<String>>) =
            (row.get("corrected"), row.get("official_names"));
        let same = corrected.is_some_and(|corrected| {
            let key = street_key(&corrected, municipality_code);
            official_names
                .iter()
                .flatten()
                .any(|name| street_key(name, municipality_code) == key)
        });
        if same {
            &mut with_official_names
        } else {
            &mut without
        }
        .insert(id);
    }
    Ok(with_official_names.difference(&without).copied().collect())
}

/// Ids of the combined streets of the municipality with linked property registry features
async fn with_pr_features(municipality_code: i32) -> Result<HashSet<i32>> {
    let rows = sqlx::query(&format!(
        "SELECT DISTINCT f.combined_street_id AS id FROM {} f JOIN {} c ON c.id = f.combined_street_id \
         WHERE c.municipality_code = $1 AND f.source = 'pr'",
        get_full_combined_street_source_links_table(),
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| row.get("id")).collect())
}

/// Ids of the complete combined streets of the municipality
pub async fn get_complete_ids(municipality_code: i32) -> Result<HashSet<i32>> {
    let rows = sqlx::query(&format!(
        "SELECT id FROM {} WHERE municipality_code = $1 AND is_complete",
        get_full_combined_streets_table()
    ))
    .bind(municipality_code)
    .fetch_all(&get_shared_pool().await)
    .await?;
    Ok(rows.iter().map(|row| row.get("id")).collect())
}

/// Compute `is_complete` of the combined streets of the municipality. A section with a discriminator
/// to propose to the RQRR is compared with its name with the discriminator (see `compared_name_sql`):
/// its sources are only those linked to the section (see `ValidationData::split`): PR once a feature is
/// linked to it, OSM once all its linked OSM streets have this name in `official_name`. A street without
/// RQRR name is compared with its normalized name, the key of its OSM streets. `completed_at` is set when a
/// street becomes complete and cleared when it is no longer complete.
/// Returns the number of complete streets
pub async fn refresh_completeness(municipality_code: i32) -> Result<usize> {
    let pool = get_shared_pool().await;
    let table = get_full_combined_streets_table();
    let mismatched: HashSet<String> = get_osm_mismatched_keys(municipality_code).await?;
    let with_osm_official_names = with_osm_official_names(municipality_code).await?;
    let with_pr_features = with_pr_features(municipality_code).await?;
    let accepted_osm_only: HashSet<String> =
        HashSet::from_iter(get_accepted_street_keys(StreetSource::Osm, municipality_code).await?);
    let accepted_rqrr_only: HashSet<String> =
        HashSet::from_iter(get_accepted_street_keys(StreetSource::Rqrr, municipality_code).await?);
    let rows = sqlx::query(&format!(
        "SELECT id, normalized, corrected, rqrr_name, is_in_rqrr, is_in_pr, is_in_osm, is_ignored, is_errored, \
         proposed_rqrr_discriminator \
         FROM {table} WHERE municipality_code = $1"
    ))
    .bind(municipality_code)
    .fetch_all(&pool)
    .await?;
    let (mut ids, mut complete, mut in_osm, mut in_pr) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in rows {
        let id: i32 = row.get("id");
        let proposed: bool = row.get("proposed_rqrr_discriminator");
        let compared_name: Option<String> = if proposed {
            row.get("corrected")
        } else {
            row.get("rqrr_name")
        };
        let compared_key = compared_name.map(|name| street_key(&name, municipality_code));
        let normalized: String = row.get("normalized");
        let (is_in_osm, is_in_pr) = if proposed {
            (
                with_osm_official_names.contains(&id),
                with_pr_features.contains(&id),
            )
        } else {
            (row.get("is_in_osm"), row.get("is_in_pr"))
        };
        ids.push(id);
        in_osm.push(is_in_osm);
        in_pr.push(is_in_pr);
        complete.push(is_complete(Completeness {
            is_in_rqrr: row.get("is_in_rqrr"),
            is_in_osm,
            is_ignored: row.get("is_ignored"),
            is_errored: row.get("is_errored"),
            osm_mismatched: compared_key
                .as_ref()
                .is_some_and(|key| mismatched.contains(key)),
            is_rqrr_absence_accepted: accepted_osm_only.contains(&normalized),
            is_osm_absence_accepted: compared_key
                .is_some_and(|key| accepted_rqrr_only.contains(&key)),
        }));
    }
    sqlx::query(&format!(
        r#"
        UPDATE {table} AS t SET is_complete = u.complete, is_in_osm = u.in_osm, is_in_pr = u.in_pr,
            completed_at = CASE WHEN NOT u.complete THEN NULL ELSE COALESCE(t.completed_at, now()) END
        FROM unnest($1::int[], $2::bool[], $3::bool[], $4::bool[]) AS u(id, complete, in_osm, in_pr)
        -- Only the streets that change are written: the comparison of the RQRR and OSM streets is kept while the
        -- rows of the combined streets are the same (see `get_osm_mismatched_streets`)
        WHERE t.id = u.id
            AND (t.is_complete, t.is_in_osm, t.is_in_pr) IS DISTINCT FROM (u.complete, u.in_osm, u.in_pr)
        "#
    ))
    .bind(&ids)
    .bind(&complete)
    .bind(&in_osm)
    .bind(&in_pr)
    .execute(&pool)
    .await?;
    Ok(complete.iter().filter(|&&c| c).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_complete() {
        let all = Completeness {
            is_in_rqrr: true,
            is_in_osm: true,
            ..Default::default()
        };
        let cases = [
            ("in RQRR and OSM", all, true),
            (
                "not in RQRR",
                Completeness {
                    is_in_rqrr: false,
                    ..all
                },
                false,
            ),
            (
                "not in OSM",
                Completeness {
                    is_in_osm: false,
                    ..all
                },
                false,
            ),
            (
                "ignored",
                Completeness {
                    is_ignored: true,
                    ..all
                },
                false,
            ),
            (
                "errored",
                Completeness {
                    is_errored: true,
                    ..all
                },
                false,
            ),
            (
                "not in RQRR, absence accepted",
                Completeness {
                    is_in_rqrr: false,
                    is_rqrr_absence_accepted: true,
                    ..all
                },
                true,
            ),
            (
                "not in OSM, absence accepted",
                Completeness {
                    is_in_osm: false,
                    is_osm_absence_accepted: true,
                    ..all
                },
                true,
            ),
            (
                "not in RQRR, absence from OSM accepted",
                Completeness {
                    is_in_rqrr: false,
                    is_osm_absence_accepted: true,
                    ..all
                },
                false,
            ),
            (
                "not in RQRR, absence accepted, ignored",
                Completeness {
                    is_in_rqrr: false,
                    is_rqrr_absence_accepted: true,
                    is_ignored: true,
                    ..all
                },
                false,
            ),
            (
                "RQRR/OSM difference",
                Completeness {
                    osm_mismatched: true,
                    ..all
                },
                false,
            ),
        ];
        for (name, completeness, expected) in cases {
            assert_eq!(is_complete(completeness), expected, "{name}");
        }
    }
}
