use anyhow::Result;

/// Validate if input is a municipality code (format: 1-5 digits, possibly with leading zeros)
pub fn is_municipality_code(input: &str) -> bool {
    let trimmed = input.trim();
    !trimmed.is_empty() && trimmed.len() <= 5 && trimmed.chars().all(|c| c.is_ascii_digit())
}

/// Parse municipality code from string input, removing leading zeros
/// Returns the integer value of the municipality code
///
/// # Examples
/// ```
/// use backend::utils::municipality::parse_municipality_code;
///
/// assert_eq!(parse_municipality_code("01234").unwrap(), 1234);
/// assert_eq!(parse_municipality_code("1234").unwrap(), 1234);
/// assert_eq!(parse_municipality_code("00001").unwrap(), 1);
/// assert_eq!(parse_municipality_code("1").unwrap(), 1);
/// ```
pub fn parse_municipality_code(input: &str) -> Result<i32> {
    let trimmed = input.trim();

    if !is_municipality_code(trimmed) {
        return Err(anyhow::Error::msg(format!(
            "Invalid municipality code format: {}",
            input
        )));
    }

    // Parse as integer to remove leading zeros
    let code = trimmed.parse::<i32>()?;

    if code <= 0 {
        return Err(anyhow::Error::msg(format!(
            "Municipality code must be positive: {}",
            code
        )));
    }

    Ok(code)
}

/// Convert integer municipality code to string with optional zero padding
///
/// # Examples
/// ```
/// use backend::utils::municipality::format_municipality_code;
///
/// assert_eq!(format_municipality_code(1234, false), "1234");
/// assert_eq!(format_municipality_code(1234, true), "01234");
/// assert_eq!(format_municipality_code(1, true), "00001");
/// ```
pub fn format_municipality_code(code: i32, pad_zeros: bool) -> String {
    if pad_zeros {
        format!("{:05}", code)
    } else {
        code.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_municipality_code() {
        // Valid codes (1-5 digits)
        assert!(is_municipality_code("1"));
        assert!(is_municipality_code("12"));
        assert!(is_municipality_code("123"));
        assert!(is_municipality_code("1234"));
        assert!(is_municipality_code("12345"));
        assert!(is_municipality_code("1023"));
        assert!(is_municipality_code("01234")); // With leading zeros
        assert!(is_municipality_code("00001")); // With leading zeros
        assert!(is_municipality_code(" 67890 "));

        // Invalid codes
        assert!(!is_municipality_code("123456")); // Too long
        assert!(!is_municipality_code("12a45")); // Contains letter
        assert!(!is_municipality_code("Montreal")); // Text
        assert!(!is_municipality_code("")); // Empty
        assert!(!is_municipality_code("   ")); // Only whitespace
    }

    #[test]
    fn test_parse_municipality_code() {
        // Valid codes - should remove leading zeros
        assert_eq!(parse_municipality_code("1234").unwrap(), 1234);
        assert_eq!(parse_municipality_code("01234").unwrap(), 1234);
        assert_eq!(parse_municipality_code("00001").unwrap(), 1);
        assert_eq!(parse_municipality_code("1").unwrap(), 1);
        assert_eq!(parse_municipality_code("12345").unwrap(), 12345);
        assert_eq!(parse_municipality_code(" 01023 ").unwrap(), 1023);

        // Invalid codes - should return errors
        assert!(parse_municipality_code("123456").is_err()); // Too long
        assert!(parse_municipality_code("12a45").is_err()); // Contains letter
        assert!(parse_municipality_code("Montreal").is_err()); // Text
        assert!(parse_municipality_code("").is_err()); // Empty
        assert!(parse_municipality_code("0").is_err()); // Zero
        assert!(parse_municipality_code("00000").is_err()); // All zeros
    }

    #[test]
    fn test_format_municipality_code() {
        // Without padding
        assert_eq!(format_municipality_code(1234, false), "1234");
        assert_eq!(format_municipality_code(1, false), "1");
        assert_eq!(format_municipality_code(12345, false), "12345");

        // With padding
        assert_eq!(format_municipality_code(1234, true), "01234");
        assert_eq!(format_municipality_code(1, true), "00001");
        assert_eq!(format_municipality_code(12345, true), "12345");
    }
}
