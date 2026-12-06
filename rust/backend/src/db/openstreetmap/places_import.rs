//! Named OSM places (islands, lakes, rivers, camps...) within map bounds, from the main OSM API (see
//! `places_as_overpass`), stored in the OSM places table. A RQRR segment naming a place instead of a
//! street is valid when an OSM place of the same name contains it. The places are only downloaded on
//! demand, within the bounds of the map, a whole municipality having too many.

use anyhow::{Context, Result};
use serde_json::Value;
use sqlx::{Postgres, QueryBuilder, Transaction};

use crate::db::openstreetmap::connection::get_full_places_table;
use crate::db::openstreetmap::streets_import::Bounds;

/// Places per insert query
const PLACES_BATCH_SIZE: usize = 500;
/// Tags of a place, in the order giving its kind when it has several
pub(crate) const PLACE_TAG_KEYS: [&str; 6] = [
    "place", "natural", "water", "waterway", "leisure", "tourism",
];
/// `waterway` values of a line, even when closed (e.g. a stream around an island)
const LINEAR_WATERWAYS: [&str; 5] = ["river", "stream", "canal", "ditch", "drain"];

/// A named OSM place
#[derive(Debug, PartialEq)]
pub struct OsmPlace {
    pub element_type: String,
    pub element_id: i64,
    pub name: String,
    pub official_name: Option<String>,
    /// First tag of `PLACE_TAG_KEYS`, e.g. `place=islet`
    pub kind: String,
    /// WKT Point of a node, LineString of a way or MultiLineString of the member ways of a relation
    pub wkt: String,
    /// Whether the lines are the outline of an area, built as a polygon when stored
    pub is_area: bool,
}

/// Places of an Overpass `out geom` response (see `places_as_overpass`); the elements without name,
/// place tag or geometry are skipped
///
/// * `response` - Overpass JSON response
pub fn parse_places(response: &str) -> Result<Vec<OsmPlace>> {
    let json: Value = serde_json::from_str(response).context("Invalid Overpass response")?;
    Ok(json["elements"]
        .as_array()
        .context("No elements in the Overpass response")?
        .iter()
        .filter_map(place)
        .collect())
}

/// WKT coordinates of an Overpass `geometry` array, `None` when it has less than 2 points
fn line_coordinates(geometry: &Value) -> Option<String> {
    let points: Vec<String> = geometry
        .as_array()?
        .iter()
        .filter_map(|point| {
            Some(format!(
                "{} {}",
                point["lon"].as_f64()?,
                point["lat"].as_f64()?
            ))
        })
        .collect();
    (points.len() >= 2).then(|| format!("({})", points.join(", ")))
}

/// Place of an Overpass element, `None` without name, place tag or geometry
fn place(element: &Value) -> Option<OsmPlace> {
    let tags = &element["tags"];
    let tag = |key: &str| tags[key].as_str();
    let kind = PLACE_TAG_KEYS
        .iter()
        .find_map(|key| tag(key).map(|value| format!("{key}={value}")))?;
    let element_type = element["type"].as_str()?;
    let (wkt, is_area) = match element_type {
        "node" => (
            format!(
                "POINT({} {})",
                element["lon"].as_f64()?,
                element["lat"].as_f64()?
            ),
            false,
        ),
        "way" => {
            let points = element["geometry"].as_array()?;
            let is_linear = tag("waterway").is_some_and(|value| LINEAR_WATERWAYS.contains(&value));
            let is_closed = points.len() >= 4 && points.first() == points.last();
            (
                format!("LINESTRING{}", line_coordinates(&element["geometry"])?),
                is_closed && !is_linear,
            )
        }
        "relation" => {
            let lines: Vec<String> = element["members"]
                .as_array()?
                .iter()
                .filter(|member| member["type"] == "way")
                .filter_map(|member| line_coordinates(&member["geometry"]))
                .collect();
            if lines.is_empty() {
                return None;
            }
            (
                format!("MULTILINESTRING({})", lines.join(", ")),
                matches!(tag("type"), Some("multipolygon" | "boundary")),
            )
        }
        _ => return None,
    };
    Some(OsmPlace {
        element_type: element_type.to_string(),
        element_id: element["id"].as_i64()?,
        name: tag("name")?.to_string(),
        official_name: tag("official_name").map(str::to_string),
        kind,
        wkt,
        is_area,
    })
}

/// Replace the OSM places with a node within the bounds by the downloaded ones. The OSM API returns the
/// elements with a node within the bounds only (see `osm_api`): a stored place crossing the bounds between
/// two of its nodes, e.g. a lake larger than the map view, is not downloaded, and is kept.
///
/// * `transaction` - Transaction of the replacement
/// * `places` - Downloaded places
/// * `bounds` - Bounds of the downloaded area
///
/// Returns the number of places stored.
pub async fn store_places(
    transaction: &mut Transaction<'_, Postgres>,
    places: &[OsmPlace],
    bounds: Bounds,
) -> Result<usize> {
    let table = get_full_places_table();
    let [west, south, east, north] = bounds;
    // The bounding boxes are compared first, with the spatial index, before the nodes of each place
    sqlx::query(&format!(
        "DELETE FROM {table} WHERE geog && ST_MakeEnvelope($1, $2, $3, $4, 4326)::geography AND EXISTS ( \
             SELECT 1 FROM ST_DumpPoints(geog::geometry) AS node \
             WHERE node.geom && ST_MakeEnvelope($1, $2, $3, $4, 4326))"
    ))
    .bind(west)
    .bind(south)
    .bind(east)
    .bind(north)
    .execute(&mut **transaction)
    .await?;
    for batch in places.chunks(PLACES_BATCH_SIZE) {
        let mut insert = QueryBuilder::<Postgres>::new(format!(
            "INSERT INTO {table} (osm_id, element_type, element_id, name, official_name, kind, geog) "
        ));
        insert.push_values(batch, |mut row, place| {
            row.push_bind(format!("{}/{}", place.element_type, place.element_id))
                .push_bind(&place.element_type)
                .push_bind(place.element_id)
                .push_bind(&place.name)
                .push_bind(&place.official_name)
                .push_bind(&place.kind)
                // The outline of a broken multipolygon is kept as lines
                .push("(SELECT CASE WHEN ")
                .push_bind_unseparated(place.is_area)
                .push_unseparated(
                    " THEN COALESCE(ST_BuildArea(g), g) ELSE g END::geography FROM ST_GeomFromText(",
                )
                .push_bind_unseparated(&place.wkt)
                .push_unseparated(", 4326) AS g)");
        });
        // A place partly outside the bounds, kept by the deletion
        insert.push(
            " ON CONFLICT (osm_id) DO UPDATE SET name = EXCLUDED.name, \
             official_name = EXCLUDED.official_name, kind = EXCLUDED.kind, geog = EXCLUDED.geog",
        );
        insert.build().execute(&mut **transaction).await?;
    }
    Ok(places.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_places() {
        let square = json!([
            {"lat": 0.0, "lon": 0.0}, {"lat": 0.0, "lon": 2.0}, {"lat": 2.0, "lon": 2.0},
            {"lat": 2.0, "lon": 0.0}, {"lat": 0.0, "lon": 0.0}
        ]);
        let square_wkt = "(0 0, 2 0, 2 2, 0 2, 0 0)";
        let place =
            |element_type: &str, element_id, name: &str, kind: &str, wkt: String, is_area| {
                OsmPlace {
                    element_type: element_type.to_string(),
                    element_id,
                    name: name.to_string(),
                    official_name: None,
                    kind: kind.to_string(),
                    wkt,
                    is_area,
                }
            };
        let cases = [
            (
                "node",
                json!({"type": "node", "id": 1, "lat": 1.0, "lon": 2.0,
                       "tags": {"name": "Camp Devlin", "tourism": "camp_site"}}),
                Some(place(
                    "node",
                    1,
                    "Camp Devlin",
                    "tourism=camp_site",
                    "POINT(2 1)".to_string(),
                    false,
                )),
            ),
            (
                "closed way: an area, its kind the first place tag",
                json!({"type": "way", "id": 2, "geometry": square,
                       "tags": {"name": "Île Morton", "natural": "wood", "place": "islet",
                                "official_name": "Île Morton"}}),
                Some(OsmPlace {
                    official_name: Some("Île Morton".to_string()),
                    ..place(
                        "way",
                        2,
                        "Île Morton",
                        "place=islet",
                        format!("LINESTRING{square_wkt}"),
                        true,
                    )
                }),
            ),
            (
                "closed river: a line",
                json!({"type": "way", "id": 3, "geometry": square,
                       "tags": {"name": "Rivière à Mars", "waterway": "river"}}),
                Some(place(
                    "way",
                    3,
                    "Rivière à Mars",
                    "waterway=river",
                    format!("LINESTRING{square_wkt}"),
                    false,
                )),
            ),
            (
                "multipolygon relation: an area of its member ways",
                json!({"type": "relation", "id": 4,
                       "members": [{"type": "way", "geometry": square}, {"type": "node"}],
                       "tags": {"name": "Lac à Jules", "natural": "water", "type": "multipolygon"}}),
                Some(place(
                    "relation",
                    4,
                    "Lac à Jules",
                    "natural=water",
                    format!("MULTILINESTRING({square_wkt})"),
                    true,
                )),
            ),
            (
                "no name",
                json!({"type": "way", "id": 5, "geometry": square, "tags": {"place": "islet"}}),
                None,
            ),
            (
                "no place tag",
                json!({"type": "way", "id": 6, "geometry": square, "tags": {"name": "Rue A"}}),
                None,
            ),
        ];
        for (description, element, expected) in cases {
            let response = json!({ "elements": [element] }).to_string();
            assert_eq!(
                parse_places(&response).unwrap(),
                expected.into_iter().collect::<Vec<_>>(),
                "{description}"
            );
        }
    }
}
