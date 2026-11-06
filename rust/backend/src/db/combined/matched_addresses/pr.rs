//! Property registry addresses of the map, with their street keys

use super::*;

/// Property registry address of a unit, on one of the full street names of the unit
pub(in crate::db::combined) struct PrAddress {
    pub(in crate::db::combined) id_provinc: String,
    pub(in crate::db::combined) street_name: String,
    pub(in crate::db::combined) civic: i32,
    pub(in crate::db::combined) simple: bool,
    /// Units in the numeric civic letters (see `pr_letter_units`)
    pub(in crate::db::combined) letter_units: Vec<String>,
    /// Civic letter which is not a unit (e.g. A)
    suffix: Option<String>,
    /// The unit has dwellings (`building_flats`)
    pub(super) has_flats: bool,
    pub(in crate::db::combined) lon: f64,
    pub(in crate::db::combined) lat: f64,
    pub(super) in_bounds: bool,
}

/// Area of the property registry addresses to get
pub(in crate::db::combined) enum Area {
    /// West, south, east, north
    Bounds([f64; 4]),
    /// Municipality code
    Municipality(i32),
}

/// Maximum number of units of a property registry range of numeric civic letters, beyond which it is not
/// taken as units
const MAX_LETTER_UNITS: u32 = 100;

/// Units in the numeric civic letters of a property registry address: the start letter (38 and 1 is unit 1 of
/// 38), every unit of a range on the same civic number (38-1 - 38-3 is units 1 to 3 of 38), none when the
/// letters are not numeric
fn pr_letter_units(
    civic_start: i32,
    letter_start: Option<&str>,
    civic_end: Option<i32>,
    letter_end: Option<&str>,
) -> Vec<String> {
    let Some(start) = letter_start.and_then(|l| l.parse::<u32>().ok()) else {
        return vec![];
    };
    let end = letter_end
        .and_then(|l| l.parse::<u32>().ok())
        .filter(|end| {
            civic_end.unwrap_or(civic_start) == civic_start
                && (start..start + MAX_LETTER_UNITS).contains(end)
        })
        .unwrap_or(start);
    (start..=end).map(|unit| unit.to_string()).collect()
}

/// Label of a property registry address on the map: its civic number with its civic letter (38A) or its units
/// in the numeric civic letters (1-38, 1-38 à 3-38)
pub(super) fn address_label(address: &PrAddress) -> String {
    let civic = address.civic;
    match address.letter_units.as_slice() {
        [] => format!("{civic}{}", address.suffix.as_deref().unwrap_or_default()),
        [unit] => format!("{unit}-{civic}"),
        [first, .., last] => format!("{first}-{civic} à {last}-{civic}"),
    }
}

/// Property registry addresses by municipality code: of the municipality, or of the municipalities of the units
/// in the bounds, with the civic numbers of the units in the bounds
pub(in crate::db::combined) async fn pr_addresses(
    area: Area,
) -> Result<HashMap<i32, Vec<PrAddress>>> {
    let pool = get_shared_pool(None).await;
    let (filter, in_bounds) = match area {
        Area::Bounds(_) => (
            "p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography",
            "p.geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography",
        ),
        Area::Municipality(_) => ("a.code_int = $1", "true"),
    };
    let sql = format!(
        r#"
        WITH bbox AS (
            SELECT DISTINCT a.code_int, a.address_civic_number_start AS civic
            FROM {units} p
            JOIN {addresses} a ON a.id_provinc = p.id_provinc
            WHERE {filter}
                AND a.address_civic_number_start IS NOT NULL AND a.code_int IS NOT NULL
        )
        SELECT a.code_int, a.id_provinc, upper(a.address_street_name) AS short_name, b.civic,
            a.address_civic_letter_start IS NULL AND a.address_app_number IS NULL
                AND a.address_civic_number_end IS NULL AS simple,
            a.address_civic_letter_start AS letter_start, a.address_civic_number_end AS civic_end,
            a.address_civic_letter_end AS letter_end,
            COALESCE(p.building_flats, 0) > 0 AS has_flats,
            ST_X(p.geog::geometry) AS lon, ST_Y(p.geog::geometry) AS lat,
            {in_bounds} AS in_bounds
        FROM bbox b
        JOIN {addresses} a ON a.code_int = b.code_int AND a.address_civic_number_start = b.civic
        JOIN {units} p ON p.id_provinc = a.id_provinc
        WHERE p.geog IS NOT NULL AND a.address_street_name IS NOT NULL
        "#,
        units = get_full_property_registry_table(),
        addresses = get_full_pr_addresses_table(),
    );
    let query = sqlx::query(&sql);
    let query = match area {
        Area::Bounds(bounds) => bounds
            .into_iter()
            .fold(query, |query, value| query.bind(value)),
        Area::Municipality(code) => query.bind(code),
    };
    let rows = query.fetch_all(&pool).await?;
    let mut by_code: HashMap<i32, Vec<sqlx::postgres::PgRow>> = HashMap::new();
    for row in rows {
        by_code.entry(row.get("code_int")).or_default().push(row);
    }
    let mut addresses = HashMap::new();
    for (code, rows) in by_code {
        // The full street names (with generic, link and orientation) are only in the street names view.
        // All the names of the municipality: filtering them by the ids of the rows (`&&`) compares
        // every pair of ids, much slower than reading them all
        let names: Vec<(String, Vec<String>)> = sqlx::query_as(&format!(
            "SELECT street_name, id_provincs FROM {} WHERE municipality_code = $1",
            get_full_pr_street_names_view()
        ))
        .bind(code)
        .fetch_all(&pool)
        .await?;
        let mut names_by_id: HashMap<&str, Vec<&String>> = HashMap::new();
        for (name, ids) in &names {
            for id in ids {
                names_by_id.entry(id).or_default().push(name);
            }
        }
        let mut code_addresses = Vec::new();
        for row in &rows {
            let id: String = row.get("id_provinc");
            let short_name: String = row.get("short_name");
            for name in names_by_id.get(id.as_str()).into_iter().flatten() {
                if !name.to_uppercase().contains(&short_name) {
                    continue;
                }
                code_addresses.push(PrAddress {
                    id_provinc: id.clone(),
                    street_name: (*name).clone(),
                    civic: row.get("civic"),
                    simple: row.get("simple"),
                    suffix: row
                        .get::<Option<String>, _>("letter_start")
                        .filter(|letter| letter.parse::<u32>().is_err()),
                    letter_units: pr_letter_units(
                        row.get("civic"),
                        row.get("letter_start"),
                        row.get("civic_end"),
                        row.get("letter_end"),
                    ),
                    has_flats: row.get("has_flats"),
                    lon: row.get("lon"),
                    lat: row.get("lat"),
                    in_bounds: row.get("in_bounds"),
                });
            }
        }
        addresses.insert(code, code_addresses);
    }
    Ok(addresses)
}

/// Street keys of each property registry address: the key of its linked section on a street in sections,
/// none when it is on a street in sections without a link (doubtful), else the keys of its street name; and
/// the keys of its street name in every case
pub(in crate::db::combined) async fn pr_keys(
    code: i32,
    addresses: &[PrAddress],
) -> Result<Vec<(Vec<String>, Vec<String>)>> {
    let names: Vec<&String> = addresses.iter().map(|a| &a.street_name).collect();
    // `IN (SELECT unnest(...))` rather than `= ANY(...)`, see `rqa_addresses`
    let links: Vec<(String, String, Option<String>)> = sqlx::query_as(&format!(
        "SELECT l.source_id, l.source_street_name, c.rqrr_name FROM {} l \
         LEFT JOIN {} c ON c.id = l.combined_street_id \
         WHERE l.source = 'pr' AND l.source_street_name IN (SELECT unnest($1::varchar[]))",
        get_full_combined_street_source_links_table(),
        get_full_combined_streets_table()
    ))
    .bind(&names)
    .fetch_all(&get_shared_pool(None).await)
    .await?;
    let mut keys_by_name: HashMap<String, Vec<String>> = HashMap::new();
    for (key, names) in get_pr_names_by_key(code).await? {
        for name in names {
            keys_by_name.entry(name).or_default().push(key.clone());
        }
    }
    Ok(addresses
        .iter()
        .map(|address| {
            let name_keys = keys_by_name
                .get(&address.street_name)
                .cloned()
                .unwrap_or_default();
            let section = links
                .iter()
                .find(|(id, name, _)| *id == address.id_provinc && *name == address.street_name);
            let keys = match section {
                Some((_, _, rqrr_name)) => rqrr_name.iter().map(|n| street_key(n, code)).collect(),
                None if links
                    .iter()
                    .any(|(_, name, _)| *name == address.street_name) =>
                {
                    vec![]
                }
                None => name_keys.clone(),
            };
            (keys, name_keys)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_label() {
        let cases = [
            ("civic only", None, vec![], "38"),
            ("suffix", Some("A"), vec![], "38A"),
            ("unit", None, vec!["1"], "1-38"),
            ("range of units", None, vec!["1", "2", "3"], "1-38 à 3-38"),
        ];
        for (name, suffix, units, expected) in cases {
            let address = PrAddress {
                id_provinc: String::new(),
                street_name: String::new(),
                civic: 38,
                simple: false,
                letter_units: units.into_iter().map(String::from).collect(),
                suffix: suffix.map(String::from),
                has_flats: false,
                lon: 0.0,
                lat: 0.0,
                in_bounds: true,
            };
            assert_eq!(address_label(&address), expected, "{name}");
        }
    }

    #[test]
    fn test_pr_letter_units() {
        let cases = [
            ("letter", 38, Some("A"), None, None, vec![]),
            ("no letter", 38, None, Some(40), None, vec![]),
            ("unit", 38, Some("1"), None, None, vec!["1"]),
            (
                "range",
                38,
                Some("1"),
                Some(38),
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "range without end civic",
                38,
                Some("1"),
                None,
                Some("3"),
                vec!["1", "2", "3"],
            ),
            (
                "on another civic",
                38,
                Some("1"),
                Some(40),
                Some("3"),
                vec!["1"],
            ),
            ("reversed", 38, Some("3"), Some(38), Some("1"), vec!["3"]),
            ("too long", 38, Some("1"), Some(38), Some("500"), vec!["1"]),
            ("letter end", 38, Some("1"), Some(38), Some("C"), vec!["1"]),
        ];
        for (name, civic, start, civic_end, end, expected) in cases {
            assert_eq!(
                pr_letter_units(civic, start, civic_end, end),
                expected,
                "{name}"
            );
        }
    }
}
