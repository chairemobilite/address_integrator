//! Serde helpers reading and writing an optional `Point` as a GeoJSON geometry, for the `geog`
//! fields of the source records (`#[serde(deserialize_with = "...", serialize_with = "...")]`)

use geo_types::{Geometry, Point};
use serde::{de::Error, Deserializer, Serializer};

/// Read an optional GeoJSON geometry, which must be a point
///
/// * `deserializer` - Serde deserializer of the field
///
/// Errors when the geometry is not a point.
pub(crate) fn deserialize_optional_point<'de, D>(
    deserializer: D,
) -> Result<Option<Point<f64>>, D::Error>
where
    D: Deserializer<'de>,
{
    match geojson::de::deserialize_optional_geometry(deserializer)? {
        Some(Geometry::Point(point)) => Ok(Some(point)),
        Some(_) => Err(D::Error::custom(
            "Expected Point geometry, got other geometry type",
        )),
        None => Ok(None),
    }
}

/// Write an optional point as a GeoJSON geometry, or as null
///
/// * `point` - Point of the field
/// * `serializer` - Serde serializer of the field
pub(crate) fn serialize_optional_point<S>(
    point: &Option<Point<f64>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match point {
        Some(point) => geojson::ser::serialize_geometry(&Geometry::Point(*point), serializer),
        None => serializer.serialize_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Record {
        #[serde(
            deserialize_with = "deserialize_optional_point",
            serialize_with = "serialize_optional_point",
            default
        )]
        geog: Option<Point<f64>>,
    }

    #[test]
    fn test_round_trip() {
        let cases = [
            (
                r#"{"geog":{"type":"Point","coordinates":[-73.5,45.5]}}"#,
                Some(Point::new(-73.5, 45.5)),
            ),
            (r#"{"geog":null}"#, None),
        ];
        for (json, expected) in cases {
            let record: Record = serde_json::from_str(json).unwrap();
            assert_eq!(record.geog, expected, "{json}");
            assert_eq!(serde_json::to_string(&record).unwrap(), json);
        }
    }

    #[test]
    fn test_not_a_point() {
        let json = r#"{"geog":{"type":"LineString","coordinates":[[0,0],[1,1]]}}"#;
        assert!(serde_json::from_str::<Record>(json).is_err());
    }
}
