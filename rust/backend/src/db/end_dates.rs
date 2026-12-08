//! End dates of the rows of the sources

/// SQL condition true when a RQRR road segment or a RQA address has ended: its end date is past. Both
/// sources keep their ended rows, often along the row replacing them. An end date later than now, not
/// seen in these sources, keeps the row until then.
/// * `column` - End date column, e.g. `date_fin` or `r.date_fin`
pub(crate) fn is_ended_sql(column: &str) -> String {
    format!("({column} IS NOT NULL AND {column} <= now())")
}
