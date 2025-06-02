pub mod addresses;
pub mod administrative_regions;
pub mod element_code_values;
pub mod element_codes;
pub mod mrcs;
pub mod municipalities;
pub mod odonym_components;
pub mod odonyms;
pub mod postal_codes;

// Re-export main functions
pub use addresses::{insert_addresses_batch, process_addresses_file};
pub use administrative_regions::{
    insert_administrative_regions_batch, process_administrative_regions_file,
};
pub use element_code_values::{insert_element_code_values_batch, process_element_code_values_file};
pub use element_codes::{insert_element_codes_batch, process_element_codes_file};
pub use mrcs::{insert_mrcs_batch, process_mrcs_file};
pub use municipalities::{insert_municipalities_batch, process_municipalities_file};
pub use odonym_components::{insert_odonym_components_batch, process_odonym_components_file};
pub use odonyms::{insert_odonyms_batch, process_odonyms_file};
pub use postal_codes::{insert_postal_codes_batch, process_postal_codes_file};

/// Convert DGEQ date format (YY-M-D or YY-M-D HH:MM:SS) to PostgreSQL ISO format (YYYY-MM-DD or YYYY-MM-DD HH:MM:SS)
pub fn format_dgeq_date(date_str: &str) -> Option<String> {
    if date_str.is_empty() {
        return None;
    }

    // Parse the DGEQ date format
    let parts: Vec<&str> = date_str.trim().split(' ').collect();
    if parts.is_empty() {
        return Some(date_str.to_string()); // Return as-is if empty
    }

    let date_parts: Vec<&str> = parts[0].split('-').collect();
    if date_parts.len() != 3 {
        return Some(date_str.to_string()); // Return as-is if not in expected format
    }

    // Parse year, month, and day
    let year = match date_parts[0].parse::<u32>() {
        Ok(y) if y < 100 => {
            // Assume 2-digit year: if less than 50, it's 2000+, otherwise 1900+
            if y < 50 {
                2000 + y
            } else {
                1900 + y
            }
        }
        Ok(y) => y,                                  // Already 4-digit
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    let month = match date_parts[1].parse::<u32>() {
        Ok(m) => m,
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    let day = match date_parts[2].parse::<u32>() {
        Ok(d) => d,
        Err(_) => return Some(date_str.to_string()), // Return as-is on parse error
    };

    // Format to ISO 8601
    if parts.len() == 1 {
        // Date only format
        Some(format!("{:04}-{:02}-{:02}", year, month, day))
    } else {
        // Date and time format
        Some(format!("{:04}-{:02}-{:02} {}", year, month, day, parts[1]))
    }
}

/// Process an Option<String> date field from DGEQ format to PostgreSQL format
pub fn process_date_field(date: &Option<String>) -> Option<String> {
    date.as_ref().and_then(|d| format_dgeq_date(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_dgeq_date() {
        // Test 2-digit year < 50 (assumed to be 2000+) - date only
        assert_eq!(format_dgeq_date("23-1-15"), Some("2023-01-15".to_string()));
        assert_eq!(format_dgeq_date("00-1-15"), Some("2000-01-15".to_string()));

        // Test 2-digit year >= 50 (assumed to be 1900+) - date only
        assert_eq!(format_dgeq_date("97-8-16"), Some("1997-08-16".to_string()));
        assert_eq!(format_dgeq_date("50-1-1"), Some("1950-01-01".to_string()));

        // Test 2-digit year < 50 (assumed to be 2000+) - with time
        assert_eq!(
            format_dgeq_date("23-1-15 10:30:00"),
            Some("2023-01-15 10:30:00".to_string())
        );
        assert_eq!(
            format_dgeq_date("00-1-15 10:30:00"),
            Some("2000-01-15 10:30:00".to_string())
        );

        // Test 2-digit year >= 50 (assumed to be 1900+) - with time
        assert_eq!(
            format_dgeq_date("96-1-1 00:00:00"),
            Some("1996-01-01 00:00:00".to_string())
        );

        // Test 4-digit year - with time
        assert_eq!(
            format_dgeq_date("2023-12-31 23:59:59"),
            Some("2023-12-31 23:59:59".to_string())
        );

        // Test edge case: year 49 vs 50
        assert_eq!(format_dgeq_date("49-12-31"), Some("2049-12-31".to_string()));
        assert_eq!(format_dgeq_date("50-1-1"), Some("1950-01-01".to_string()));

        // Test empty string
        assert_eq!(format_dgeq_date(""), None);

        // Test malformed date
        assert_eq!(
            format_dgeq_date("invalid-date"),
            Some("invalid-date".to_string())
        );
    }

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
