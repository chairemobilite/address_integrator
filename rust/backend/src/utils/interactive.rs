use dialoguer::Confirm;
use std::io::{self, IsTerminal};

/// Ask a yes/no confirmation, answered yes by `--yes`
///
/// * `prompt` - Question shown to the user
/// * `yes` - Whether `--yes` was given, confirming without prompting
///
/// Errors without a terminal and without `--yes`, instead of blocking or reading an empty answer.
pub fn confirm(prompt: &str, yes: bool) -> anyhow::Result<bool> {
    if yes {
        return Ok(true);
    }
    if !io::stdin().is_terminal() {
        anyhow::bail!(
            "Confirmation needed in non-interactive mode ({prompt}); pass --yes to confirm"
        );
    }
    Confirm::new()
        .with_prompt(prompt)
        .default(false)
        .interact()
        .map_err(|e| anyhow::anyhow!("Failed to read the confirmation: {e}"))
}

#[cfg(test)]
mod tests {
    // Note: Interactive functions are difficult to test automatically
    // These would require mocking user input or integration tests
}
