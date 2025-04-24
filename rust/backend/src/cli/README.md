# Rust CLI Tools

## StatCanOda Import Tool

A command-line tool to import Statistics Canada Open Database of Addresses (ODA) data from CSV files into the database.

### Prerequisites

- Rust and Cargo installed
- Database connection configured in environment variables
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
- `-t, --table <name>`: Table name to insert data into (default: from environment variable or 'statistics_canada_oda')
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the table before inserting data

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
    - `DB_STAT_CAN_ODA_TABLE`: Default table name (optional)

### Examples

Import data from a CSV file:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2023.csv
```

Import with a custom batch size:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2023.csv -b 500
```

Import to a specific table:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2023.csv -t quebec_2023
```

Dry run (validate without inserting):

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2023.csv --dry-run
```

Truncate the table before importing:

```bash
cargo run --bin import-statcan-oda -- -f ./data/statcan_oda_quebec_2023.csv -d
```

### CSV Format

The CSV file should have the same format as used in the TypeScript importer, matching the `StatCanOdaCsvRecord` type.
