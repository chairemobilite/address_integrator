# DGEQ Import Tool

A command-line tool to import DGEQ (Direction générale des élections du Québec) data from multiple CSV files into the database. This tool handles the import of various related data types including municipalities, odonyms, addresses, and more.

## Prerequisites

- Rust and Cargo installed
- Database connection configured in `.env`
- CSV files with DGEQ data for each required table
- CSV separator must be ";" and you must convert all files from Windows-1252 CRLF to UTF-8 LF manually before import

## Building the Tool

```bash
cargo build --release
```

## Usage

After building, you can run the tool using:

```bash
cargo run --bin import-dgeq -- \
    -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -g REGION_ADMINISTRATIVE.csv
```

Or directly after installation:

```bash
./target/release/import-dgeq \
    -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -g REGION_ADMINISTRATIVE.csv
```

## Options

- `-m, --municipalities-file <path>`: Path to the municipalities CSV file (required)
- `-o, --odonyms-file <path>`: Path to the odonyms CSV file (required)
- `-c, --odonym-components-file <path>`: Path to the odonym components CSV file (required)
- `-a, --addresses-file <path>`: Path to the addresses CSV file (required)
- `-e, --element-codes-file <path>`: Path to the element codes CSV file (required)
- `-v, --element-code-values-file <path>`: Path to the element code values CSV file (required)
- `-p, --postal-codes-file <path>`: Path to the postal codes CSV file (required)
- `-r, --mrcs-file <path>`: Path to the MRCs CSV file (required)
- `-g, --administrative-regions-file <path>`: Path to the administrative regions CSV file (required)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the tables before inserting data
- `--skip-db`: Skip all database operations (useful for testing)

## Environment Variables

The tool looks for the following environment variables:

- `DATABASE_URL`: Full PostgreSQL connection string
- Or individual connection parameters:
    - `DB_DGEQ_SCHEMA`: Database schema
    - `DB_DGEQ_TABLE_MUNICIPALITIES`: Table name for municipalities
    - `DB_DGEQ_TABLE_ODONYMS`: Table name for odonyms
    - `DB_DGEQ_TABLE_ODONYM_COMPONENTS`: Table name for odonym components
    - `DB_DGEQ_TABLE_ADDRESSES`: Table name for addresses
    - `DB_DGEQ_TABLE_ELEMENT_CODES`: Table name for element codes
    - `DB_DGEQ_TABLE_ELEMENT_CODE_VALUES`: Table name for element code values
    - `DB_DGEQ_TABLE_POSTAL_CODES`: Table name for postal codes
    - `DB_DGEQ_TABLE_MRCS`: Table name for MRCs
    - `DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS`: Table name for administrative regions

## Examples

Import data from all CSV files:

```bash
cargo run --bin import-dgeq -- \
   -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -g REGION_ADMINISTRATIVE.csv
```

Import with a custom batch size:

```bash
cargo run --bin import-dgeq -- \
    -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -g REGION_ADMINISTRATIVE.csv \
    -b 500
```

Dry run (validate without inserting):

```bash
cargo run --bin import-dgeq -- \
    -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -d REGION_ADMINISTRATIVE.csv \
    --dry-run
```

Truncate the tables before importing:

```bash
cargo run --bin import-dgeq -- \
    -m LP1E01_MUNCP.csv \
    -o LP1E02_ODONM.csv \
    -c PI2E05_COMPS_ODONM.csv \
    -a LP1E03_NO_CIVQ.csv \
    -e PI2E03_ELEMN_CODE.csv \
    -v PI2E06_VALR_ELEMN_CODE.csv \
    -p PI2E08_CODE_POSTL.csv \
    -r MUNICIPALITE_REG_COMTE.csv \
    -g REGION_ADMINISTRATIVE.csv \
    -d
```

## CSV Format Requirements

The tool expects CSV files with specific column structures for each data type:

### Municipalities CSV Format

- `id`: Unique identifier
- `code`: Municipality code
- `name`: Municipality name
- `sortable_name`: Sortable version of the name
- `mrc_id`: Reference to MRC
- `administrative_region_id`: Reference to administrative region

### Odonyms CSV Format

- `id`: Unique identifier
- `name`: Odonym name
- `mtq_number`: MTQ number
- `entity_type`: Entity type
- `code_int`: Municipality code
- `municipality_id`: Reference to municipality
- `designation`: Designation
- `code_int_before_merger`: Municipality code before merger
- `municipality_before_merger_id`: Reference to municipality before merger
- `designation_before_merger`: Designation before merger
- `decision_date`: Decision date
- `publication_date`: Publication date
- `linguistic_origin`: Linguistic origin
- `specific_part`: Specific part
- `generic_part`: Generic part
- `gender`: Gender

### Odonym Components CSV Format

- `id`: Unique identifier
- `name`: Component name
- `type`: Component type
- `sortable_name`: Sortable version of the name

### Addresses CSV Format

- `id`: Unique identifier
- `civic_number`: Civic number
- `civic_number_suffix`: Civic number suffix
- `unit_number`: Unit number
- `unit_number_suffix`: Unit number suffix
- `odonym_id`: Reference to odonym
- `municipality_id`: Reference to municipality
- `postal_code_id`: Reference to postal code

### Element Codes CSV Format

- `id`: Unique identifier
- `code`: Element code
- `name`: Element name
- `description`: Element description

### Element Code Values CSV Format

- `id`: Unique identifier
- `element_code_id`: Reference to element code
- `value`: Value
- `description`: Value description

### Postal Codes CSV Format

- `id`: Unique identifier
- `code`: Postal code
- `municipality_id`: Reference to municipality
- `odonym_id`: Reference to odonym

### MRCs CSV Format

- `id`: Unique identifier
- `code`: MRC code
- `name`: MRC name
- `sortable_name`: Sortable version of the name
- `administrative_region_id`: Reference to administrative region

### Administrative Regions CSV Format

- `id`: Unique identifier
- `code`: Region code
- `name`: Region name
- `sortable_name`: Sortable version of the name

## Import Process

The import process follows a specific order to maintain referential integrity:

1. Administrative Regions (no dependencies)
2. MRCs (depends on administrative regions)
3. Municipalities (depends on MRCs and administrative regions)
4. Element Codes (no dependencies)
5. Element Code Values (depends on element codes)
6. Odonym Components (no dependencies)
7. Odonyms (depends on municipalities and odonym components)
8. Addresses (depends on odonyms)
9. Postal Codes (depends on municipalities and odonyms)

## Tables outside the migrations

The DGEQ schema can also hold survey sampling objects, created by hand and read by no code of this
repository: `sample_all`, `od_nationale_2025_samples` and the `stratified_sample_with_surplus` view.
They are not imported by this tool nor created by the migrations: keep them when cleaning the schema.

## Error Handling

The tool includes comprehensive error handling:

- Validates all input files before processing
- Checks database connection and table existence
- Handles CSV parsing errors gracefully
- Provides detailed error messages
- Creates a summary log file after successful import

## Performance

The tool is optimized for performance:

- Uses batch processing for database inserts
- Implements progress tracking
- Provides performance metrics in the summary
- Supports parallel processing where possible
