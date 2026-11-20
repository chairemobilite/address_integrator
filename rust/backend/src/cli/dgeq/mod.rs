pub mod addresses;
pub mod administrative_regions;
pub mod element_code_values;
pub mod element_codes;
pub mod mrcs;
pub mod municipalities;
pub mod odonym_components;
pub mod odonyms;
pub mod postal_codes;
pub mod table_import;

use shared::types::dgeq::format_dgeq_date;
pub use table_import::{insert_dgeq_batch, process_dgeq_file, DgeqCsvTable};

/// Process an Option<String> date field from DGEQ format to PostgreSQL format
pub fn process_date_field(date: &Option<String>) -> Option<String> {
    date.as_ref().and_then(|d| format_dgeq_date(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_date_field() {
        // Test Some with valid date
        assert_eq!(
            process_date_field(&Some("96-1-1 00:00:00".to_string())),
            Some("1996-01-01 00:00:00".to_string())
        );

        // Test None
        assert_eq!(process_date_field(&None), None);

        // Test Some with empty string
        assert_eq!(process_date_field(&Some("".to_string())), None);
    }
}
