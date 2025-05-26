# Rust CLI Tools

## StatCanOda Import Tool

A command-line tool to import Statistics Canada Open Database of Addresses (ODA) data from CSV files into the database.

### Prerequisites

- Rust and Cargo installed
- Database connection configured in `.env` in root directory (rust/../.env)
- CSV file with StatCanOda data

### Building the Tool

```bash
cargo build --release
```

### Usage

After building, you can run the tool using:

```bash
cargo run --bin import-statcan-oda -- -f <path-to-csv-file>
```

Or directly after installation:

```bash
./target/release/import-statcan-oda -f <path-to-csv-file>
```

### Options

- `-f, --file <path>`: Path to the CSV file (required)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the table before inserting data
- `--skip-db`: Skip all database operations (useful for testing file processing)

### Environment Variables

The tool looks for the following environment variables:

- `DATABASE_URL`: Full PostgreSQL connection string
- Or individual connection parameters:
    - `DB_STAT_CAN_ODA_HOST`: Database host
    - `DB_STAT_CAN_ODA_PORT`: Database port
    - `DB_STAT_CAN_ODA_USER`: Database user
    - `DB_STAT_CAN_ODA_PASSWORD`: Database password
    - `DB_STAT_CAN_ODA_NAME`: Database name
    - `DB_STAT_CAN_ODA_SCHEMA`: Database schema
    - `DB_STAT_CAN_ODA_TABLE`: Default table name

### Examples

Import data from a CSV file:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2024.csv
```

Import with a custom batch size:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2024.csv -b 500
```

Dry run (validate without inserting):

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2024.csv --dry-run
```

Truncate the table before importing:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2024.csv -d
```

Skip database operations (for file processing testing only):

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2024.csv --skip-db
```

### CSV Format

The CSV file should have the following columns that match the `StatCanOdaCsvRecord` type:

- `id`: Unique identifier
- `group_id`: Group ID
- `source_id`: Source ID
- `pruid`: Provider ID
- `provider`: Provider name
- `csduid`: Census subdivision ID
- `csdname`: Census subdivision name
- `unit`: Unit number with suffix
- `street_no`: Civic number with suffix
- `street`: Full street name
- `str_name`: Street name
- `str_type`: Street type
- `str_dir`: Street direction
- `full_addr`: Full address
- `city`: City name
- `city_pcs`: City name (imputed)
- `str_name_pcs`: Street name (imputed)
- `str_type_pcs`: Street type (imputed)
- `str_dir_pcs`: Street direction (imputed)
- `postal_code`: Postal code
- `latitude`: Latitude coordinate
- `longitude`: Longitude coordinate
