//! Custom color extensions for the colored crate
use colored::Colorize;

/// Trait to add custom color methods to strings and string-like types
pub trait CustomColors {
    /// Colors the text orange using RGB values
    fn orange(&self) -> colored::ColoredString;
}

impl<T: AsRef<str>> CustomColors for T {
    fn orange(&self) -> colored::ColoredString {
        // Standard orange color (RGB: 255, 165, 0)
        self.as_ref().truecolor(255, 165, 0)
    }
}

/// Convenience function to create an orange-colored string
pub fn orange<T: AsRef<str>>(text: T) -> colored::ColoredString {
    text.orange()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orange_coloring() {
        let text = "Hello Orange!";
        let colored_text = text.orange();

        // Test that the method works (we can't easily test the actual color output)
        assert!(colored_text.to_string().contains("Hello Orange!"));
    }

    #[test]
    fn test_convenience_functions() {
        let text = "Test";

        // Test that convenience functions work
        let _ = orange(text);
    }
}
