# Street Name Validation CLI

A command-line interface for validating street names (odonyms) in Quebec municipalities across multiple data sources.

## Features

- **Municipality Selection**: Choose a municipality by:
    - 5-digit municipality code (e.g., `12345`)
    - Municipality name with fuzzy search (e.g., `Montreal`)
- **Interactive Search**: Autocomplete functionality for municipality names
- **Multi-Source Analysis**: Compares street names from:
    - Property Registry
    - Quebec Odonyms
    - OpenStreetMap
    - Statistics Canada ODA
    - DGEQ (Directeur général des élections du Québec)
    - RQA
    - RQRR
- **Perfect Matches**: Streets whose normalized name is in RQRR, Property Registry and OpenStreetMap are saved automatically; the other sources are recorded when present
- **Smart Similarity Detection**: Uses both full name and core name similarity metrics
- **Interactive Decision Making**: Guides users through resolving street name discrepancies
- **Database Integration**: Connects to multiple Quebec data sources
- **Colorful Output**: User-friendly colored terminal output
- **CSV Export**: Exports street names for further analysis

## Usage

### Running the CLI

```bash
# From the rust/backend directory
cargo run --bin street-validator [OPTIONS]
```

### Command-line Options

- `--stop-at-all-streets` or `-s`: Show all streets in prompts, including perfect matches and streets with high confidence
- `--municipality-code <CODE>` or `-m <CODE>`: Municipality code to validate (1-5 digits). If provided, skips interactive municipality selection

### Examples

```bash
# Run with interactive municipality selection
cargo run --bin street-validator

# Run with specific municipality code (skips municipality selection)
cargo run --bin street-validator --municipality-code 66023

# Run with municipality code and show all streets
cargo run --bin street-validator -m 66023 -s

# Run with just the stop-at-all-streets flag (still asks for municipality)
cargo run --bin street-validator --stop-at-all-streets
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

3. **Show All Streets Option**: If not provided as a command-line option, you'll be prompted:
    ```
    Show all streets in prompts (including perfect matches)?
    > No (default)
      Yes
    ```

### Output

The CLI displays:

- Selected municipality ID, code, and name
- Street name counts from different data sources
- Match groups with potential variants
- Interactive prompts for resolving discrepancies
- CSV exports of street names from each source

### Interactive Prompts

For streets with potential variants:

```
--- Match Group ---
Likely Correct Street: 'avenue maple' (Sources: Property Registry, Quebec Odonyms, DGEQ, RQA)
  -> Potential Variant: 'rue maple' (Core Similarity: 100.00%, Sources: OpenStreetMap, Statistics Canada ODA)

(1 of 42) The street "rue maple" seems to be a variant of "avenue maple". What do you want to do?
> keep as is as a separate street name (k)
  replace by similar name found in other sources (r)
  add as alternate name (a)
  ignore for all municipalities (i)
  ignore only for this municipality (m)
  add to the investigate/validate later list (v)
  edit name (e)
  proposed or under construction (recheck in the future) (f)
```

## Database Requirements

The CLI requires:

- PostgreSQL database with Quebec municipalities data
- Environment variables configured for database connections to multiple sources
- Properly configured schemas for all data sources

## Development

### Testing

```bash
cargo test street_name_validator
```

### Code Structure

- `Municipality`: Simple struct for CLI display
- `AllStreets`: Container for street names from all sources
- `StreetParser`: Advanced street name comparison logic
- `normalize_street_name()`: Standardization for comparison
- `analyze_and_display_results()`: Core analysis algorithm
- `run_street_name_validator_cli()`: Main CLI entry point

## Future Features

This CLI is the foundation for street name validation functionality that will include:

- Querying street names from multiple data sources
- Comparing street names across OpenStreetMap and RQA
- Validation and normalization of street names
- Geometry display when available
- Export capabilities for validation results
