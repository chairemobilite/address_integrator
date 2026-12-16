//! Why a RQRR road segment or an OSM street differs from the other source (see `osm_mismatches`), to
//! show the user what to correct.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sqlx::Row;

use super::connection::get_full_road_segments_table;
use super::osm_endpoint_gaps::{street_key, ENDPOINT_GAP_TOLERANCE_METERS};
use super::queries::{is_excluded_sql, is_place_name, is_virtual_sql, osm_compared_name_sql};
use crate::db::get_shared_pool;
use crate::db::openstreetmap::connection::{get_full_places_table, get_full_streets_table};
use crate::db::openstreetmap::named_streets::compared_streets_sql;
use crate::db::quebec_odonyms::queries::fetch_streets_by_municipality_code;
use crate::utils::street_names::{discriminator, parse_street};
use shared::types::parsed_street::ParsedStreet;

/// Source of a street selected on the map
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StreetSource {
    Rqrr,
    Osm,
}

/// Street names, with their municipality code, of a RQRR road segment (its named sides) or of an
/// OSM street (its `official_name` when present, otherwise its `name`)
pub(crate) async fn selected_street_names(
    source: StreetSource,
    id: i32,
) -> Result<Vec<(String, i32)>> {
    let query = match source {
        StreetSource::Rqrr => {
            let side = |side: &str| {
                format!(
                    "SELECT {}, municipality_code_{side} FROM {} \
                     WHERE id = $1 AND NOT {}",
                    osm_compared_name_sql(side),
                    get_full_road_segments_table(),
                    is_excluded_sql(side)
                )
            };
            format!("{} UNION {}", side("gauche"), side("droite"))
        }
        StreetSource::Osm => format!(
            "SELECT compared_name, municipality_code FROM {} AS o WHERE id = $1",
            compared_streets_sql()
        ),
    };
    let pool = get_shared_pool().await;
    let rows = sqlx::query(&query).bind(id).fetch_all(&pool).await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            Some((
                row.get::<Option<String>, _>(0)?,
                row.get::<Option<i32>, _>(1)?,
            ))
        })
        .collect())
}

/// What differs between a RQRR road segment side or an OSM street and the other source
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OsmMismatchKind {
    /// RQRR side naming a place, without OSM place of this name here
    PlaceMissing,
    /// RQRR side naming a place, whose nearest OSM place has another name
    PlaceName,
    /// Partly farther than the tolerance from the street of the same name of the other source
    Geometry,
    /// Within the tolerance of the street of the same name of the other source, which is itself partly farther
    /// than the tolerance from this street here: one of the two is to correct
    OtherGeometry,
    /// No named street of the other source here, and none of this name elsewhere in the municipality
    Missing,
    /// The OSM name is the RQRR name without its discriminator: the OSM `official_name` is to add
    OsmMissingDiscriminator,
    /// Along a street with another name in the other source
    DifferentName,
}

/// Kind of the difference of a street with the other source
/// * `source` - Source of the street
/// * `name`, `other_name`, `is_place`, `outside_meters` - As in `OsmMismatchReason`
fn mismatch_kind(
    source: StreetSource,
    name: &str,
    other_name: Option<&str>,
    is_place: bool,
    outside_meters: Option<f64>,
) -> OsmMismatchKind {
    if is_place {
        return match other_name {
            Some(_) => OsmMismatchKind::PlaceName,
            None => OsmMismatchKind::PlaceMissing,
        };
    }
    // A different name here comes first: the streets with the same name may be elsewhere in the municipality
    let Some(other_name) = other_name.filter(|other| *other != name) else {
        return match outside_meters {
            // Covered by the other source: it differs by the street of the other source near it
            Some(0.0) => OsmMismatchKind::OtherGeometry,
            Some(_) => OsmMismatchKind::Geometry,
            None => OsmMismatchKind::Missing,
        };
    };
    let (rqrr_name, osm_name) = match source {
        StreetSource::Rqrr => (name, other_name),
        StreetSource::Osm => (other_name, name),
    };
    let osm_misses_discriminator = discriminator(rqrr_name).is_some_and(|discriminator| {
        rqrr_name.strip_suffix(&format!(" ({discriminator})")) == Some(osm_name)
    });
    if osm_misses_discriminator {
        OsmMismatchKind::OsmMissingDiscriminator
    } else {
        OsmMismatchKind::DifferentName
    }
}

/// Difference of a named side of a RQRR road segment, or of an OSM street, with the other source
#[derive(Debug, Serialize)]
pub struct OsmMismatchReason {
    /// Municipality of the side of the road segment, or of the OSM street
    pub municipality_code: i32,
    pub kind: OsmMismatchKind,
    /// Name compared: the RQRR odonym of the side, or the OSM `official_name` when present, otherwise `name`
    pub name: String,
    /// Name of the street of the other source that covers most of this one within the tolerance, none
    /// when no street of the other source is that close. Among the streets covering the same length,
    /// e.g. all those within the tolerance of a segment shorter than it, the one closest in shape (by
    /// Hausdorff distance), not a crossing street.
    pub other_name: Option<String>,
    /// Whether `name` is the OSM `official_name`, which a user may not see when looking for the error
    pub is_official_name: bool,
    /// Whether `other_name` is the OSM `official_name`
    pub other_is_official_name: bool,
    /// Whether `name` names a place (see `is_place_name`), compared with the OSM places: `other_name` is
    /// then the name of the nearest OSM place within the tolerance
    pub is_place: bool,
    /// Length, in meters, of this street farther than the tolerance from the streets of the other
    /// source with exactly the same name, none when the other source has no street with this name
    pub outside_meters: Option<f64>,
    /// Length, in meters, of the streets of the other source with exactly the same name within the tolerance
    /// of this one that is farther than the tolerance from the streets of this source with this name; none
    /// without such a street near it
    pub other_outside_meters: Option<f64>,
    /// Components of `name`, none when it cannot be parsed
    pub street: Option<ParsedStreet>,
    /// Components of `other_name`
    pub other_street: Option<ParsedStreet>,
    /// Components of the Odonymie Québec odonyms of the municipality with this name, with any discriminator or
    /// none: the official spelling of the name both sources should have. Empty when it has none, and in
    /// `get_street_mismatch_reasons`.
    pub qo_streets: Vec<ParsedStreet>,
    /// Whether the OSM street with the OSM name of this difference has `official_name`, `official_name:left`
    /// and `official_name:right` tags that were refused because they do not agree (see `get_official_names`):
    /// its `name` was compared instead. Always false in `get_street_mismatch_reasons`.
    pub osm_official_names_disagree: bool,
}

/// Matching key (see `street_key`) without its discriminator
fn base_key(key: &str) -> &str {
    key.split(" (").next().unwrap_or(key)
}

/// Sets the Odonymie Québec odonyms (`qo_streets`) of each difference, by the municipality code of its name
async fn set_qo_streets(reasons: &mut [(i32, OsmMismatchReason)]) -> Result<()> {
    let mut codes: Vec<i32> = reasons.iter().map(|(code, _)| *code).collect();
    codes.sort_unstable();
    codes.dedup();
    for code in codes {
        let odonyms: Vec<ParsedStreet> = fetch_streets_by_municipality_code(code)
            .await?
            .iter()
            .filter_map(|odonym| parse_street(&odonym.street_name, code).ok())
            .collect();
        for (_, reason) in reasons.iter_mut().filter(|(c, _)| *c == code) {
            let key = street_key(&reason.name, code);
            reason.qo_streets = odonyms
                .iter()
                .filter(|odonym| base_key(&odonym.normalized) == base_key(&key))
                .cloned()
                .collect();
        }
    }
    Ok(())
}

/// Differences of the RQRR road segment (one per named side differing from OSM) or of the OSM street
/// with the other source, empty when it matches. The streets of the other source are those of the
/// same municipality. A street within the tolerance of the other source has the difference of the streets of
/// the other source near it (see `OsmMismatchKind::OtherGeometry` and `get_osm_mismatches`).
pub async fn get_osm_mismatch_reasons(
    source: StreetSource,
    id: i32,
) -> Result<Vec<OsmMismatchReason>> {
    let place_names = place_side_names(source, id).await?;
    let mut reasons = place_reasons(id, &place_names).await?;
    reasons.extend(
        get_street_mismatch_reasons(source, &[id])
            .await?
            .into_iter()
            .filter(|(_, code, reason)| !place_names.contains(&(reason.name.clone(), *code)))
            .map(|(_, code, reason)| (code, reason)),
    );
    set_qo_streets(&mut reasons).await?;
    let disagreeing_names = get_names_with_disagreeing_official_names(source, id).await?;
    Ok(reasons
        .into_iter()
        .map(|(_, mut reason)| {
            let osm_name = match source {
                StreetSource::Rqrr => reason.other_name.as_ref(),
                StreetSource::Osm => Some(&reason.name),
            };
            reason.osm_official_names_disagree =
                osm_name.is_some_and(|name| disagreeing_names.contains(name));
            reason
        })
        .collect())
}

/// `name` of the OSM street, or of the OSM streets within the tolerance of the RQRR road segment, whose
/// `official_name`, `official_name:left` and `official_name:right` tags were refused because they do not agree
/// (see `get_official_names`)
async fn get_names_with_disagreeing_official_names(
    source: StreetSource,
    id: i32,
) -> Result<Vec<String>> {
    let selected = match source {
        StreetSource::Osm => "o.id = $1".to_string(),
        StreetSource::Rqrr => format!(
            "ST_DWithin(o.geog, (SELECT geog FROM {} WHERE id = $1), {ENDPOINT_GAP_TOLERANCE_METERS})",
            get_full_road_segments_table()
        ),
    };
    let query = format!(
        "SELECT DISTINCT o.name FROM {} o WHERE o.official_names_disagree AND o.name IS NOT NULL AND {selected}",
        get_full_streets_table()
    );
    Ok(sqlx::query_scalar(&query)
        .bind(id)
        .fetch_all(&get_shared_pool().await)
        .await?)
}

/// Differences of the RQRR road segments or of the OSM streets with the streets of the other source, as in
/// `get_osm_mismatch_reasons`, without comparing the place names with the OSM places: for each one, the id of
/// its road segment or street and the municipality code of its name
pub async fn get_street_mismatch_reasons(
    source: StreetSource,
    ids: &[i32],
) -> Result<Vec<(i32, i32, OsmMismatchReason)>> {
    let rqrr_side = |side: &str| {
        format!(
            "SELECT 'rqrr' AS source, id, {} AS name, false AS official, \
             municipality_code_{side} AS code, geog FROM {} WHERE NOT {}",
            osm_compared_name_sql(side),
            get_full_road_segments_table(),
            is_excluded_sql(side)
        )
    };
    let selected_source = match source {
        StreetSource::Rqrr => "rqrr",
        StreetSource::Osm => "osm",
    };
    let query = format!(
        r#"
        WITH lines AS (
            SELECT source, id, name, official, code, ST_Transform(geog::geometry, 32198) AS geom
            FROM ({gauche} UNION ALL {droite}
                UNION ALL SELECT 'osm', id, compared_name, is_official, municipality_code, geog FROM {osm} AS o
            ) AS l
            WHERE code = ANY($4) AND geog IS NOT NULL
        ), selected AS (
            SELECT DISTINCT ON (id, name, code) * FROM lines WHERE source = $1 AND id = ANY($2)
        )
        SELECT s.id, s.name, s.code, s.official AS is_official_name, other.name AS other_name,
            COALESCE(other.official, false) AS other_is_official_name, same_name.outside_meters,
            near_same_name.other_outside_meters
        FROM selected s
        LEFT JOIN LATERAL (
            SELECT o.name, o.official FROM lines o
            WHERE o.source <> s.source AND o.code = s.code AND ST_DWithin(o.geom, s.geom, $3)
            -- Then the name of the selected line, for a street of the other source with a name per side
            ORDER BY ST_Length(ST_Intersection(s.geom, ST_Buffer(o.geom, $3))) DESC,
                ST_HausdorffDistance(s.geom, o.geom), o.name = s.name DESC
            LIMIT 1
        ) AS other ON true
        LEFT JOIN LATERAL (
            SELECT ST_Length(ST_Difference(s.geom, ST_Buffer(ST_Union(o.geom), $3))) AS outside_meters
            FROM lines o
            WHERE o.source <> s.source AND o.code = s.code AND o.name = s.name
            HAVING COUNT(*) > 0
        ) AS same_name ON true
        LEFT JOIN LATERAL (
            SELECT SUM(ST_Length(ST_Difference(o.geom, (
                SELECT ST_Buffer(ST_Union(own.geom), $3) FROM lines own
                WHERE own.source = s.source AND own.code = s.code AND own.name = s.name
            )))) AS other_outside_meters
            FROM lines o
            WHERE o.source <> s.source AND o.code = s.code AND o.name = s.name
                AND ST_DWithin(o.geom, s.geom, $3)
        ) AS near_same_name ON true
        WHERE same_name.outside_meters IS DISTINCT FROM 0 OR near_same_name.other_outside_meters > 0
        "#,
        gauche = rqrr_side("gauche"),
        droite = rqrr_side("droite"),
        osm = compared_streets_sql(),
    );
    let pool = get_shared_pool().await;
    let codes: Vec<i32> = sqlx::query_scalar(&format!(
        "SELECT code FROM ({} UNION ALL {} UNION ALL SELECT 'osm', id, name, false, municipality_code, geog FROM {}) AS l \
         WHERE source = $1 AND id = ANY($2) AND code IS NOT NULL",
        rqrr_side("gauche"),
        rqrr_side("droite"),
        get_full_streets_table()
    ))
    .bind(selected_source)
    .bind(ids)
    .fetch_all(&pool)
    .await?;
    let rows = sqlx::query(&query)
        .bind(selected_source)
        .bind(ids)
        .bind(ENDPOINT_GAP_TOLERANCE_METERS)
        .bind(&codes)
        .fetch_all(&pool)
        .await?;
    Ok(rows
        .iter()
        .map(|row| {
            let code: i32 = row.get("code");
            let name: String = row.get("name");
            let other_name: Option<String> = row.get("other_name");
            let outside_meters: Option<f64> = row.get("outside_meters");
            let reason = OsmMismatchReason {
                municipality_code: code,
                kind: mismatch_kind(source, &name, other_name.as_deref(), false, outside_meters),
                street: parse_street(&name, code).ok(),
                other_street: other_name
                    .as_deref()
                    .and_then(|other| parse_street(other, code).ok()),
                name,
                other_name,
                is_official_name: row.get("is_official_name"),
                other_is_official_name: row.get("other_is_official_name"),
                is_place: false,
                outside_meters,
                other_outside_meters: row.get("other_outside_meters"),
                qo_streets: Vec::new(),
                osm_official_names_disagree: false,
            };
            (row.get("id"), code, reason)
        })
        .collect())
}

/// Names, with their municipality code, of the sides of a virtual RQRR road segment naming a place (see
/// `is_place_name`), empty for another segment or an OSM street
async fn place_side_names(source: StreetSource, id: i32) -> Result<Vec<(String, i32)>> {
    if matches!(source, StreetSource::Osm) {
        return Ok(Vec::new());
    }
    let is_virtual: Option<bool> = sqlx::query_scalar(&format!(
        "SELECT {} FROM {} WHERE id = $1",
        is_virtual_sql(),
        get_full_road_segments_table()
    ))
    .bind(id)
    .fetch_optional(&get_shared_pool().await)
    .await?;
    if is_virtual != Some(true) {
        return Ok(Vec::new());
    }
    Ok(selected_street_names(source, id)
        .await?
        .into_iter()
        .filter(|(name, code)| is_place_name(name, *code))
        .collect())
}

/// Differences of the place names of a RQRR road segment with the OSM places: none for a name of an OSM
/// place within the tolerance, otherwise the name of the nearest OSM place within it, if any; each with the
/// municipality code of its name
async fn place_reasons(
    segment_id: i32,
    place_names: &[(String, i32)],
) -> Result<Vec<(i32, OsmMismatchReason)>> {
    let query = format!(
        "SELECT COALESCE(p.official_name, p.name) AS other_name, \
         p.official_name IS NOT NULL AS other_is_official_name, \
         COALESCE($2 IN (p.name, p.official_name), false) AS same_name \
         FROM {} p JOIN {} s ON ST_DWithin(p.geog, s.geog, $3) WHERE s.id = $1 \
         ORDER BY same_name DESC, ST_Distance(p.geog, s.geog) LIMIT 1",
        get_full_places_table(),
        get_full_road_segments_table()
    );
    let pool = get_shared_pool().await;
    let mut reasons = Vec::new();
    for (name, code) in place_names {
        let nearest = sqlx::query(&query)
            .bind(segment_id)
            .bind(name)
            .bind(ENDPOINT_GAP_TOLERANCE_METERS)
            .fetch_optional(&pool)
            .await?;
        if nearest
            .as_ref()
            .is_some_and(|row| row.get::<bool, _>("same_name"))
        {
            continue;
        }
        let other_name: Option<String> = nearest.as_ref().map(|row| row.get("other_name"));
        let reason = OsmMismatchReason {
            municipality_code: *code,
            kind: mismatch_kind(StreetSource::Rqrr, name, other_name.as_deref(), true, None),
            street: parse_street(name, *code).ok(),
            other_street: other_name
                .as_deref()
                .and_then(|other| parse_street(other, *code).ok()),
            name: name.clone(),
            other_name,
            is_official_name: false,
            other_is_official_name: nearest
                .is_some_and(|row| row.get::<bool, _>("other_is_official_name")),
            is_place: true,
            outside_meters: None,
            other_outside_meters: None,
            qo_streets: Vec::new(),
            osm_official_names_disagree: false,
        };
        reasons.push((*code, reason));
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mismatch_kind() {
        struct Case {
            description: &'static str,
            source: StreetSource,
            name: &'static str,
            other_name: Option<&'static str>,
            is_place: bool,
            outside_meters: Option<f64>,
            expected: OsmMismatchKind,
        }
        let cases = [
            Case {
                description: "place without OSM place",
                source: StreetSource::Rqrr,
                name: "Île Bizard",
                other_name: None,
                is_place: true,
                outside_meters: None,
                expected: OsmMismatchKind::PlaceMissing,
            },
            Case {
                description: "place with another OSM name",
                source: StreetSource::Rqrr,
                name: "Île Bizard",
                other_name: Some("L'Île-Bizard"),
                is_place: true,
                outside_meters: None,
                expected: OsmMismatchKind::PlaceName,
            },
            Case {
                description: "same name here, partly too far",
                source: StreetSource::Osm,
                name: "Rue Principale",
                other_name: Some("Rue Principale"),
                is_place: false,
                outside_meters: Some(42.0),
                expected: OsmMismatchKind::Geometry,
            },
            Case {
                description:
                    "same name here, within the tolerance of a street partly too far from it",
                source: StreetSource::Rqrr,
                name: "Rue Principale",
                other_name: Some("Rue Principale"),
                is_place: false,
                outside_meters: Some(0.0),
                expected: OsmMismatchKind::OtherGeometry,
            },
            Case {
                description: "no street here, same name elsewhere",
                source: StreetSource::Rqrr,
                name: "Rue Principale",
                other_name: None,
                is_place: false,
                outside_meters: Some(120.0),
                expected: OsmMismatchKind::Geometry,
            },
            Case {
                description: "no street here nor of this name",
                source: StreetSource::Osm,
                name: "Rue Principale",
                other_name: None,
                is_place: false,
                outside_meters: None,
                expected: OsmMismatchKind::Missing,
            },
            Case {
                description: "OSM street without the RQRR discriminator",
                source: StreetSource::Osm,
                name: "Chemin Boudreau",
                other_name: Some("Chemin Boudreau (Cap-aux-Meules)"),
                is_place: false,
                outside_meters: None,
                expected: OsmMismatchKind::OsmMissingDiscriminator,
            },
            Case {
                description: "RQRR segment whose OSM street lacks its discriminator",
                source: StreetSource::Rqrr,
                name: "Chemin Boudreau (Cap-aux-Meules)",
                other_name: Some("Chemin Boudreau"),
                is_place: false,
                outside_meters: Some(15.0),
                expected: OsmMismatchKind::OsmMissingDiscriminator,
            },
            Case {
                description: "RQRR segment without the discriminator of the OSM street",
                source: StreetSource::Rqrr,
                name: "Chemin Boudreau",
                other_name: Some("Chemin Boudreau (Cap-aux-Meules)"),
                is_place: false,
                outside_meters: None,
                expected: OsmMismatchKind::DifferentName,
            },
            Case {
                description: "another name with a discriminator",
                source: StreetSource::Osm,
                name: "Chemin Principal",
                other_name: Some("Route 199 (Fatima)"),
                is_place: false,
                outside_meters: None,
                expected: OsmMismatchKind::DifferentName,
            },
            Case {
                description: "same letters, another case",
                source: StreetSource::Osm,
                name: "Rue De Lorimier",
                other_name: Some("Rue de Lorimier"),
                is_place: false,
                outside_meters: None,
                expected: OsmMismatchKind::DifferentName,
            },
        ];
        for case in cases {
            assert_eq!(
                mismatch_kind(
                    case.source,
                    case.name,
                    case.other_name,
                    case.is_place,
                    case.outside_meters
                ),
                case.expected,
                "{}",
                case.description
            );
        }
    }
}
