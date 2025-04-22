# CLI Tools

## StatCanOda Import Tool

A command-line tool to import Statistics Canada Open Database of Addresses (ODA) data from CSV files into the database.

### Prerequisites

- Node.js and Yarn installed
- Database connection configured in `.env.json`
- CSV file with StatCanOda data

### Installation

The tool is part of the project and will be compiled when you run:

```bash
yarn compile
```

### Usage

After compilation, you can run the tool using:

```bash
yarn import:statcanoda -f <path-to-csv-file>
```

Or directly:

```bash
node backend/dist/cli/importStatCanOda.js -f <path-to-csv-file>
```

### Options

- `-f, --file <path>`: Path to the CSV file (required)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `-t, --table <name>`: Table name to insert data into (default: from environment variable or 'statistics_canada_oda')
- `--dry-run`: Run without inserting data into the database

### Examples

Import data from a CSV file:

```bash
yarn import:statcanoda -f ./data/statcan_oda_quebec_2023.csv
```

Import with a custom batch size:

```bash
yarn import:statcanoda -f ./data/statcan_oda_quebec_2023.csv -b 500
```

Import to a specific table:

```bash
yarn import:statcanoda -f ./data/statcan_oda_quebec_2023.csv -t quebec_2023
```

Dry run (validate without inserting):

```bash
yarn import:statcanoda -f ./data/statcan_oda_quebec_2023.csv --dry-run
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
