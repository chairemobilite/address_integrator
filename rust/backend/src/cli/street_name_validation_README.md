# Street Name Validation CLI

A command-line interface for validating street names (odonyms) in Quebec municipalities.

## Features

- **Municipality Selection**: Choose a municipality by:
    - 5-digit municipality code (e.g., `12345`)
    - Municipality name with fuzzy search (e.g., `Montreal`)
- **Interactive Search**: Autocomplete functionality for municipality names
- **Database Integration**: Connects to the Quebec municipalities database
- **Colorful Output**: User-friendly colored terminal output

## Usage

### Running the CLI

```bash
# From the rust/backend directory
cargo run --bin street-name-validation
```

### Input Options

1. **Municipality Code**: Enter a 5-digit code directly

    ```
    Enter municipality code (5 digits) or municipality name: 66023
    ✅ Found municipality: Montréal (66023)
    ```

2. **Municipality Name**: Enter a partial or full municipality name
    ```
    Enter municipality code (5 digits) or municipality name: montr
    Select a municipality:
    > Montréal (66023)
      Montréal-Est (66032)
      Montréal-Ouest (66087)
    ```

### Output

The CLI displays:

- Selected municipality ID, code, and name
- Confirmation of successful selection
- Placeholder for future street name validation features

## Database Requirements

The CLI requires:

- PostgreSQL database with Quebec municipalities data
- Environment variables configured for database connection:
    - `DB_HOST`
    - `DB_PORT`
    - `DB_USER`
    - `DB_PASSWORD`
    - `DB_NAME`
    - `DB_QUEBEC_MUNICIPALITIES_SCHEMA` (optional, defaults to "public")
    - `DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES` (optional, defaults to "quebec_municipalities")

## Development

### Testing

```bash
cargo test street_name_validation
```

### Code Structure

- `Municipality`: Simple struct for CLI display
- `search_municipalities()`: Fuzzy search by name
- `get_municipality_by_code()`: Exact lookup by code
- `get_municipality_input()`: Interactive user input handling
- `run_street_name_validation_cli()`: Main CLI entry point

## Future Features

This CLI is the foundation for street name validation functionality that will include:

- Querying street names from multiple data sources
- Comparing street names across OpenStreetMap and Adresses Québec
- Validation and normalization of street names
- Geometry display when available
- Export capabilities for validation results
