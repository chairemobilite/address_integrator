//! End dates of the rows of the sources

/// SQL condition true when a RQRR road segment has ended: its end date is past. The RQRR keeps its ended
/// segments, often along the segment replacing them. An end date later than now, not seen in the RQRR,
/// keeps the segment until then.
/// * `column` - End date column, e.g. `date_fin` or `r.date_fin`
pub(crate) fn is_ended_sql(column: &str) -> String {
    format!("({column} IS NOT NULL AND {column} <= now())")
}
