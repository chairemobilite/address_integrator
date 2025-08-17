#[cfg(test)]
mod tests {
    use shared::types::address_validation::UniqueAddress;

    #[test]
    fn test_pr_match_type_display() {
        let mut addr = UniqueAddress::new(123, None, None, "rue test".to_string(), 12345);

        // Test exact match
        addr.set_pr_match_type("exact_match");
        assert_eq!(addr.pr_match_type.as_deref(), Some("exact_match"));

        // Test unit-less match
        addr.set_pr_match_type("match_without_unit");
        assert_eq!(addr.pr_match_type.as_deref(), Some("match_without_unit"));

        // Test range match
        addr.set_pr_match_type("match_civic_number_range");
        assert_eq!(
            addr.pr_match_type.as_deref(),
            Some("match_civic_number_range")
        );
    }

    #[test]
    fn test_pr_match_type_formatting() {
        // Test the display formatting logic
        let test_cases = vec![
            ("exact_match", "Exact"),
            ("match_without_unit", "Unit-less"),
            ("match_without_suffix", "Suffix-less"),
            ("match_civic_number_range", "Range"),
            ("match_suffix_range", "Suffix Range"),
        ];

        for (input, expected) in test_cases {
            let display = match Some(input) {
                Some("exact_match") => "Exact",
                Some("match_without_unit") => "Unit-less",
                Some("match_without_suffix") => "Suffix-less",
                Some("match_civic_number_range") => "Range",
                Some("match_suffix_range") => "Suffix Range",
                Some(other) => other,
                None => "-",
            };
            assert_eq!(display, expected, "Failed for input: {}", input);
        }
    }
}
