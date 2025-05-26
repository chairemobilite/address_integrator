# Quebec Odonyms Import Tool

A command-line tool to import Quebec odonyms data from CSV files into the database.

## Prerequisites

- Rust and Cargo installed
- Database connection configured in `.env`
- CSV files with official and desofficialized odonym data

## Building the Tool

```bash
cargo build --release
```

## Usage

After building, you can run the tool using:

```bash
cargo run --bin import-quebec-odonyms -- -o <path-to-official-csv> -f <path-to-desofficialized-csv>
```

Or directly after installation:

```bash
./target/release/import-quebec-odonyms -o <path-to-official-csv> -f <path-to-desofficialized-csv>
```

## Options

- `-o, --official-file <path>`: Path to the official odonyms CSV file (required)
- `-f, --desofficialized-file <path>`: Path to the desofficialized odonyms CSV file (required)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the tables before inserting data
- `--skip-db`: Skip all database operations (useful for testing file processing)

## Environment Variables

The tool looks for the following environment variables:

- `DATABASE_URL`: Full PostgreSQL connection string
- Or individual connection parameters:
    - `DB_QUEBEC_ODONYMS_HOST`: Database host
    - `DB_QUEBEC_ODONYMS_PORT`: Database port
    - `DB_QUEBEC_ODONYMS_USER`: Database user
    - `DB_QUEBEC_ODONYMS_PASSWORD`: Database password
    - `DB_QUEBEC_ODONYMS_NAME`: Database name
    - `DB_QUEBEC_ODONYMS_SCHEMA`: Database schema
    - `DB_QUEBEC_ODONYMS_TABLE_OFFICIAL`: Default table name for official odonyms
    - `DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED`: Default table name for desofficialized odonyms

## Examples

Import data from CSV files:

```bash
cargo run --bin import-quebec-odonyms -- -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv
```

Import with a custom batch size:

```bash
cargo run --bin import-quebec-odonyms -- -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv -b 500
```

Dry run (validate without inserting):

```bash
cargo run --bin import-quebec-odonyms -- -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv --dry-run
```

Truncate the tables before importing:

```bash
cargo run --bin import-quebec-odonyms -- -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv -d
```

Skip database operations (for file processing testing only):

```bash
cargo run --bin import-quebec-odonyms -- -o ./data/official_odonyms.csv -f ./data/desofficialized_odonyms.csv --skip-db
```

### CSV Format

#### Official Odonyms CSV Format

The official odonyms CSV file should have the following columns:

- `Identifiant`: Unique identifier (number)
- `Toponyme`: Name of the odonym (string)
- `Numero_MTQ`: MTQ number (optional string)
- `Type_entite`: Entity type (string)
- `Code_geographique`: Geographic code (number)
- `Municipalite`: Municipality name (string)
- `Designation`: Designation (optional string)
- `Code_geographique_avant_fusion`: Geographic code before merger (optional number)
- `Municipalite_avant_fusion`: Municipality name before merger (optional string)
- `Designation_avant_fusion`: Designation before merger (optional string)
- `Date_decision`: Decision date (string in date format)
- `Date_parution`: Publication date (string in date format)
- `Origine_linguistique`: Linguistic origin (optional string)
- `Partie_specifique`: Specific part (optional string)
- `Partie_generique`: Generic part (optional string)
- `Sexe`: Gender (optional string, if the street name is a person name)

#### Desofficialized Odonyms CSV Format

The desofficialized odonyms CSV file should have the following columns:

- `Identifiant`: Original identifier (number)
- `Ancien_nom_officiel`: Former official name (string)
- `Identifiant_du_nom_officiel`: Official name identifier (optional number)
- `Nom_officiel`: Official name (optional string)
- `Type_entite`: Entity type (string)
- `Code_geographique`: Geographic code (number)
- `Municipalite`: Municipality name (string)
- `Designation`: Designation (optional string)
- `Code_geographique_avant_fusion`: Geographic code before merger (optional number)
- `Municipalite_avant_fusion`: Municipality name before merger (optional string)
- `Designation_avant_fusion`: Designation before merger (optional string)
- `Date_decision`: Decision date (string in date format)
- `Origine_linguistique`: Linguistic origin (optional string)
- `Partie_specifique`: Specific part (optional string)
- `Partie_generique`: Generic part (optional string)
- `Sexe`: Gender (optional string, if the street name is a person name)

The importer will process both files and insert the records into their respective database tables, with proper progress tracking and error handling.
