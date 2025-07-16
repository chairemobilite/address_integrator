# Address Validation CLI

A command-line interface for validating addresses in Quebec municipalities across multiple data sources.

## Features

- **Municipality Selection**: Choose a municipality by:
    - 5-digit municipality code (e.g., `12345`)
    - Municipality name with fuzzy search (e.g., `Montreal`)
- **Interactive Search**: Autocomplete functionality for municipality names
- **Multi-Source Analysis**: Compares addresses from:
    - Property Registry
    - Quebec Odonyms
    - OpenStreetMap
    - Statistics Canada ODA
    - DGEQ (Directeur général des élections du Québec)
    - Adresses Québec
- **Smart Similarity Detection**: Uses address normalization and similarity metrics
- **Interactive Decision Making**: Guides users through resolving address discrepancies
- **Database Integration**: Connects to multiple Quebec data sources
- **Colorful Output**: User-friendly colored terminal output
- **CSV Export**: Exports addresses for further analysis

## Usage

### Running the CLI

```bash
# From the rust/backend directory
cargo run --bin address-validator [OPTIONS]
```

### Command-line Options

- `--stop-at-all-addresses` or `-s`: Show all addresses in prompts, including perfect matches and addresses with high confidence
- `--municipality-code <CODE>` or `-m <CODE>`: Municipality code to validate (1-5 digits). If provided, skips interactive municipality selection

### Examples

```bash
# Run with interactive municipality selection
cargo run --bin address-validator

# Run with specific municipality code (skips municipality selection)
cargo run --bin address-validator --municipality-code 66023

# Run with municipality code and show all addresses
cargo run --bin address-validator -m 66023 -s

# Run with just the stop-at-all-addresses flag (still asks for municipality)
cargo run --bin address-validator --stop-at-all-addresses
```

### Input Options

When `--municipality-code` is **not** provided, you'll be prompted to select a municipality:

1. **Municipality Code**: Enter a 1-5 digit code directly

    ```
    Enter municipality code (1-5 digits) or municipality name: 66023
    ✅ Found municipality: Montréal (66023)
    ```

2. **Municipality Name**: Enter a partial or full municipality name

    ```
    Enter municipality code (1-5 digits) or municipality name: montr
    Select a municipality:
    > Montréal (66023)
      Montréal-Est (66032)
      Montréal-Ouest (66087)
    ```

When `--municipality-code` **is** provided, the tool will validate the code and proceed directly:

```
✅ Using municipality: Montréal (66023)
```

3. **Show All Addresses Option**: If not provided as a command-line option, you'll be prompted:
    ```
    Show all addresses in prompts (including perfect matches)?
    > No (default)
      Yes
    ```

### Output

The CLI displays:

- Selected municipality ID, code, and name
- Address counts from different data sources
- Match groups with potential variants
- Interactive prompts for resolving discrepancies
- CSV exports of addresses from each source

### Interactive Prompts

For addresses with potential variants:

```
--- Match Group ---
Likely Correct Address: '123 rue Maple' (Sources: Property Registry, Quebec Odonyms, DGEQ, AQ Geo Routes)
  -> Potential Variant: '123 avenue Maple' (Core Similarity: 95.00%, Sources: OpenStreetMap, Statistics Canada ODA)

(1 of 42) The address "123 avenue Maple" seems to be a variant of "123 rue Maple". What do you want to do?
> keep as is as a separate address (k)
  replace by similar address found in other sources (r)
  add as alternate address (a)
  ignore for all municipalities (i)
  ignore only for this municipality (m)
  add to the investigate/validate later list (v)
  edit address (e)
  proposed or under construction (recheck in the future) (f)
```

## Address Validation Process

The address validation process includes:

1. **Address Normalization**: Standardizes address format across sources
2. **Unit/Apartment Detection**: Identifies and validates unit numbers
3. **Civic Number Validation**: Verifies civic numbers and suffixes
4. **Street Name Matching**: Links addresses to validated street names
5. **Postal Code Verification**: Validates postal codes where available
6. **Geographic Validation**: Ensures addresses are within municipality boundaries

## Database Requirements

The CLI requires:

- PostgreSQL database with Quebec municipalities data
- Environment variables configured for database connections to multiple sources
- Properly configured schemas for all data sources
- Validated street names from the street validation process

## Development

### Testing

```bash
cargo test address_validator
```

### Code Structure

- `Municipality`: Simple struct for CLI display
- `AllAddresses`: Container for addresses from all sources
- `AddressParser`: Advanced address comparison and normalization logic
- `normalize_address()`: Standardization for comparison
- `analyze_and_display_results()`: Core analysis algorithm
- `run_address_validator_cli()`: Main CLI entry point

## Prerequisites

Before running address validation:

1. Ensure that street name validation has been completed for the target municipality
2. Verify that all required data sources are available and accessible
3. Check that the combined street names table contains validated data

## Future Features

This CLI will include:

- Querying addresses from multiple data sources
- Comparing addresses across different data sources
- Address normalization and standardization
- Geometry validation when available
- Export capabilities for validation results
- Integration with validated street names
- Postal code validation
- Unit/apartment number validation
