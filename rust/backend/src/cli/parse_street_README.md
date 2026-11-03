# Street Parser CLI

A simple command-line tool for testing the street name parsing functionality of the Address Integrator tool.

## Overview

This tool parses a street name into its component parts using the same parsing logic used throughout the Address Integrator tool. It's useful for:

- Testing how street names are parsed
- Debugging street name parsing issues
- Understanding the street name normalization and parsing process

## Usage

### Building the Tool

```bash
# From the rust directory
cd backend && cargo build --bin parse-street
```

### Running the Tool

```bash
# From the rust directory
cd backend && cargo run --bin parse-street
```

### Command-line Options

- `-s, --street <STREET>`: Directly specify a street name to parse
- `-m, --municipality-code <CODE>`: Municipality code given to the parser (default: 1)

### Interactive Mode

If you don't specify a street name via command-line options, the tool will prompt you to enter one:

```
Enter street name to parse:
```

### Example Usage

```bash
# Parse a street name directly from the command line
cargo run --bin parse-street -- --street "Rue de la Montagne Nord"

# Run in interactive mode
cargo run --bin parse-street
```

## Output

The tool displays:

1. **Parsed Street Name Components**: A colorful display of all components
2. **Full Parsed Object**: A detailed breakdown of each component:
    - Original: The original input string
    - Corrected: The standardized version with abbreviations expanded
    - Normalized: The fully normalized version (lowercase, accents removed)
    - Generic: Street type (e.g., "Rue", "Avenue")
    - Specific: Main part of the street name
    - Determinant: Articles or prepositions (e.g., "de la", "du")
    - Orientation: Direction indicators (e.g., "Nord", "Sud-Ouest")
    - Number: Numeric prefix/suffix if present
    - Number Suffix: Ordinal indicators (e.g., "e", "th")

## Examples

### Example 1: Simple Street Name

Input:

```
Rue Principale
```

Output will show:

- Generic: "Rue"
- Specific: "Principale"
- Other components: -

### Example 2: Complex Street Name

Input:

```
3e Avenue de la Montagne Nord
```

Output will show:

- Number: 3
- Number Suffix: "e"
- Generic: "Avenue"
- Determinant: "de la"
- Specific: "Montagne"
- Orientation: "Nord"

### Example 3: Street Name with Accents

Input:

```
Boulevard René-Lévesque Est
```

Output will show both the original and normalized versions, with accents preserved in the original but removed in the normalized version.

## Notes

- The parsing logic handles Quebec-specific street naming conventions
- Normalization includes accent removal, case normalization, and abbreviation expansion
