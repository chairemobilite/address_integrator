# Quebec Municipalities Import Tool

A command-line tool to import Quebec municipalities, MRCs (Municipalités régionales de comté), and boroughs data from CSV files into the database. This tool handles the hierarchical relationships between these administrative entities with proper foreign key management.

## Prerequisites

- Rust and Cargo installed
- Database connection configured in `.env`
- CSV files with Quebec administrative data (MRCs, municipalities, and/or boroughs) (REMOVE THE BOM from the UTF-8 files)
- CSV separator must be ";" and files must be in UTF-8 format
- IMPORT geographies using [this readme](rust/backend/src/cli/import_quebec_municipalities_quebec_README.md)

## Building the Tool

```bash
cargo build --release
```

## Usage

After building, you can run the tool using:

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --boroughs-file BOROUGHS.csv
```

Or directly after installation:

```bash
./target/release/import-quebec-municipalities \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --boroughs-file BOROUGHS.csv
```

## Options

- `-m, --mrcs-file <FILE>`: Path to the MRCs CSV file (optional)
- `-u, --municipalities-file <FILE>`: Path to the municipalities CSV file (optional)
- `-a, --boroughs-file <FILE>`: Path to the boroughs CSV file (optional)
- `-b, --batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `-d, --truncate`: Truncate the tables before inserting data
- `--skip-db`: Skip all database operations (useful for testing)
- `-g, --link-geography`: Link geography data after CSV import (requires geography tables to exist)

**Note**: At least one file must be provided. Files can be imported individually or in combination.

## Environment Variables

The tool looks for the following environment variables:

- `DATABASE_URL`: Full PostgreSQL connection string
- Or individual connection parameters:
    - `DB_QUEBEC_MUNICIPALITIES_SCHEMA`: Database schema
    - `DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS`: Table name for MRCs
    - `DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES`: Table name for municipalities
    - `DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS`: Table name for boroughs

## Examples

Import all three entity types:

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --boroughs-file BOROUGHS.csv
```

Import all three entity types with geography linking:

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --boroughs-file BOROUGHS.csv \
    --link-geography
```

Import only municipalities:

```bash
cargo run --bin import-quebec-municipalities -- \
    --municipalities-file MUNICIPALITIES.csv
```

Import municipalities and link with geography data:

```bash
cargo run --bin import-quebec-municipalities -- \
    --municipalities-file MUNICIPALITIES.csv \
    --link-geography
```

Import with a custom batch size:

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --batch-size 500
```

Dry run (validate without inserting):

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --dry-run
```

Truncate tables before importing:

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --truncate
```

Skip database operations (test file processing only):

```bash
cargo run --bin import-quebec-municipalities -- \
    --mrcs-file MRCS.csv \
    --municipalities-file MUNICIPALITIES.csv \
    --skip-db
```

## Geography Data Linking

The `--link-geography` option automatically links imported administrative data with geography shapes after the CSV import completes. This feature:

- Links municipalities with their geometry from the `munic_s` table
- Links arrondissements with their geometry from the `arron_s` table
- Links MRCs with their geometry from the `mrc_s` table
- Handles the special case of "Des Chenaux" MRC name mismatch automatically
- Requires that geography tables (`munic_s`, `mrc_s`, `arron_s`) already exist in the database

**Prerequisites for geography linking**:

1. Import geography data first using [the geography import guide](import_quebec_municipalities_geography_README.md)
2. Ensure the `munic_s`, `arron_s` and `mrc_s` tables exist in your schema
3. Administrative tables must have a `geog` column of type `geometry(MultiPolygon, 4326)`

## CSV Format Requirements

The tool expects CSV files with specific column structures for each administrative entity type:

### MRCs CSV Format

The MRCs CSV should contain the following columns:

- `MRCCOD`: MRC code (unique identifier)
- `MRCNOM`: MRC name
- `MRCADR1`: Physical address line 1
- `MRCADR2`: Physical address line 2
- `MRCADR3`: Postal address line 1
- `MRCADR4`: Postal address line 2
- `MRCCODP`: Postal code
- `MRCTEL`: Phone number
- `MRCFAX`: Fax number
- `MRCCOURRIEL`: Email address
- `MRCWEB`: Website URL
- `MRCDATECONSTI`: Constitution date
- `MRCPOPUL`: Population
- `MRCREGION`: Administrative region
- `MRCCODEDESI`: Designation code
- `MRCDESCDESI`: Designation description
- `MSUPF`: Total area (km²)
- `MSUPFT`: Terrestrial area (km²)
- `PRESIDENT`: President name
- `PREFET`: Prefect name
- `TRES`: Treasurer name
- `SECTRES`: Secretary-treasurer name
- `AMENAGEMENT`: Planning manager name
- `URBANISME`: Urban planning manager name

### Municipalities CSV Format

The municipalities CSV should contain the following columns:

- `MCODE`: Municipality code (unique identifier)
- `MUNNOM`: Municipality name
- `MADR1`: Physical address line 1
- `MADR2`: Physical address line 2
- `MADR3`: Postal address line 1
- `MADR4`: Postal address line 2
- `MCODPOS`: Postal code
- `MCOURRIEL`: Email address
- `MWEB`: Website URL
- `MTEL`: Phone number
- `MFAX`: Fax number
- `MCODEDESI`: Designation code
- `MDES`: Designation
- `MGENTILE`: Demonym (gentilé)
- `REGADM`: Administrative region
- `DIVREC`: Census division
- `MRC`: MRC name (for foreign key lookup)
- `ADMREGIONALE`: Regional administration
- `HORSMRCAUTOCH`: Outside aboriginal MRC
- `MDATCONS`: Constitution date
- `MDATREGI`: Regime change date
- `MSUPERF`: Area (km²)
- `MPOPUL`: Decreed population
- `DATELEC`: Next election date
- `ELECTYPE`: Election type
- `DELECTYPE`: Election type description
- `ELECMODE`: Election mode
- `DELECMODE`: Election mode description
- `DIVTER`: Territorial division
- `MCM`: Metropolitan community
- `MCIRC`: Constituencies
- `MSUPFT`: Terrestrial area (km²)
- `MAIRE`: Mayor name
- `CON1` to `CON20`: Councillor names (20 possible councillors)
- `DIRGEN`: Director general
- `DIRSECPUB`: Public security director
- `TRES`: Treasurer
- `GREF`: Clerk
- `SECTRES`: Secretary-treasurer
- `POLIC`: Police director
- `INCEN`: Fire director
- `LOISIR`: Recreation director
- `TRVPUB`: Public works director
- `MESURG`: Emergency coordinator
- `URBAN`: Urban planning manager
- `COMMUNIC`: Communications director
- `PERMIS`: Permits manager
- `BATIM`: Building inspector

### Boroughs CSV Format

The boroughs CSV should contain the following columns:

- `ARRCOD`: Borough code (unique identifier)
- `ARRNOM`: Borough name
- `ARRVILLE`: Municipality name (for foreign key lookup)
- `ARRCODE`: Municipality code
- `ARRADR1`: Physical address line 1
- `ARRADR2`: Physical address line 2
- `ARRADR3`: Postal address line 1
- `ARRADR4`: Postal address line 2
- `ARRCODP`: Postal code
- `ARRTEL`: Phone number
- `ARRFAX`: Fax number
- `ARRCOURRIEL`: Email address
- `ARRREGION`: Administrative region
- `ARRMRC`: MRC name
- `ARRHORSMRCAUTOCH`: Outside aboriginal MRC
- `ARRCM`: Metropolitan community
- `ARRGENTILE`: Demonym (gentilé)
- `ARRADRINTERNET`: Internet address
- `ARRDATECONSTI`: Constitution date
- `ARRDATEPROELEC`: Election date
- `PRESIDENT`: President name
- `DIRECTEUR`: Director name
- `CON01` to `CON20`: Councillor names (20 possible councillors)

## Database Structure

### MRCs Table

The MRCs table stores regional county municipalities (Municipalités régionales de comté):

- `id`: Primary key (auto-generated)
- `code`: MRC code (unique identifier)
- `name`: MRC name
- `physical_address_line1`, `physical_address_line2`: Physical address
- `postal_address_line1`, `postal_address_line2`: Postal address
- `postal_code`: Postal code
- `phone`, `fax`: Contact numbers
- `email`: Email address
- `website`: Website URL
- `constitution_date`: Date of constitution
- `population`: Population count
- `region`: Administrative region
- `designation_code`, `designation_description`: Official designation
- `total_area`, `terrestrial_area`: Area measurements (km²)
- `president`, `prefect`: Leadership positions
- `treasurer`, `secretary_treasurer`: Financial positions
- `planning_manager`, `urban_planning_manager`: Planning positions
- `created_at`, `updated_at`: Timestamps

### Municipalities Table

The municipalities table stores municipal entities:

- `id`: Primary key (auto-generated)
- `code`: Municipality code (unique identifier)
- `code_int`: Integer version of the code
- `name`: Municipality name
- `mrc_id`: Foreign key reference to MRCs table
- `physical_address_line1`, `physical_address_line2`: Physical address
- `postal_address_line1`, `postal_address_line2`: Postal address
- `postal_code`: Postal code
- `email`: Email address
- `website`: Website URL
- `phone`, `fax`: Contact numbers
- `designation_code`, `designation`: Official designation
- `demonym`: Demonym (gentilé)
- `administrative_region`: Administrative region
- `census_division`: Census division
- `mrc`: MRC name (for reference)
- `regional_administration`: Regional administration
- `outside_aboriginal_mrc`: Outside aboriginal MRC status
- `constitution_date`, `regime_change_date`: Important dates
- `area_km2`: Area (km²)
- `decreed_population`: Official population
- `next_election_date`: Next election date
- `election_type`, `election_type_description`: Election type
- `election_mode`, `election_mode_description`: Election mode
- `territorial_division`: Territorial division
- `metropolitan_community`: Metropolitan community
- `constituencies`: Electoral constituencies
- `terrestrial_area`: Terrestrial area (km²)
- `mayor`: Mayor name
- `councillors`: Array of councillor names
- `director_general`: Director general
- `public_security_director`: Public security director
- `treasurer`, `clerk`, `secretary_treasurer`: Administrative positions
- `police_director`, `fire_director`: Emergency services directors
- `recreation_director`, `public_works_director`: Service directors
- `emergency_coordinator`: Emergency coordinator
- `urban_planning_manager`: Urban planning manager
- `communications_director`: Communications director
- `permits_manager`: Permits manager
- `building_inspector`: Building inspector
- `created_at`, `updated_at`: Timestamps

### Boroughs Table

The boroughs table stores borough-level entities:

- `id`: Primary key (auto-generated)
- `code`: Borough code (unique identifier)
- `name`: Borough name
- `municipality_name`: Parent municipality name
- `municipality_code`: Parent municipality code
- `municipality_id`: Foreign key reference to municipalities table
- `physical_address_line1`, `physical_address_line2`: Physical address
- `postal_address_line1`, `postal_address_line2`: Postal address
- `postal_code`: Postal code
- `phone`, `fax`: Contact numbers
- `email`: Email address
- `region`: Administrative region
- `mrc`: MRC name
- `outside_aboriginal_mrc`: Outside aboriginal MRC status
- `metropolitan_community`: Metropolitan community
- `demonym`: Demonym (gentilé)
- `website`: Internet address
- `constitution_date`, `election_date`: Important dates
- `president`, `director`: Leadership positions
- `councillors`: Array of councillor names
- `created_at`, `updated_at`: Timestamps

## Import Process

The import process follows a specific order to maintain referential integrity:

1. **File Validation**: Verifies that specified CSV files exist and are accessible
2. **Database Connection**: Establishes connection and validates table structure
3. **Optional Truncation**: Clears existing data if `--truncate` flag is used (in reverse dependency order)
4. **MRCs Import**: Processes and imports MRCs first (no dependencies)
5. **Municipalities Import**: Processes and imports municipalities (depends on MRCs for foreign keys)
6. **Boroughs Import**: Processes and imports boroughs (depends on municipalities for foreign keys)

### Foreign Key Handling

The tool automatically handles foreign key relationships:

- **MRC Lookup**: When importing municipalities, the tool creates a lookup table from MRC names to IDs
- **Municipality Lookup**: When importing boroughs, the tool creates a lookup table from municipality names to IDs
- **MRC Name Parsing**: Handles MRC names in "Name (123)" format, extracting both name and code

## Data Sources

This tool is designed to work with data from:

- **Ministère des Affaires municipales et de l'Habitation (MAMH)**: Official source for Quebec municipal data
- **Institut de la statistique du Québec (ISQ)**: Statistical data on municipalities
- **Répertoire des municipalités du Québec**: Official municipal directory
- Data files are typically provided in semicolon-separated CSV format with French headers

## Error Handling

The tool includes comprehensive error handling:

- Validates input files before processing
- Checks database connection and table existence
- Handles CSV parsing errors gracefully
- Provides detailed error messages with context
- Manages foreign key constraint violations
- Creates progress tracking for large imports

## Performance

The tool is optimized for performance:

- Uses batch processing for database inserts
- Implements progress tracking with real-time statistics
- Provides performance metrics (records per second)
- Supports parallel processing where possible
- Uses database transactions for data integrity
- Efficient foreign key lookups using in-memory hash maps

## Notes

- Files can be imported individually or in combination
- The tool respects hierarchical dependencies (MRCs → Municipalities → Boroughs)
- Foreign key relationships are automatically resolved using name-based lookups
- Councillor information is aggregated into arrays for efficient storage
- The tool handles municipal code parsing and integer conversion
- Progress bars show real-time import status for each entity type
- A summary is displayed upon completion with total statistics
- The tool is compatible with PostGIS for geographic data analysis
- All date fields are preserved as strings to maintain original formatting
- The import respects database constraints and foreign key relationships

## Troubleshooting

Common issues and solutions:

1. **File encoding issues**: Ensure CSV files are saved in UTF-8 format
2. **Column header mismatches**: Verify CSV headers match expected French field names
3. **Database connection errors**: Check `.env` configuration and database availability
4. **Foreign key constraint violations**: Ensure parent entities (MRCs) are imported before dependent entities (municipalities)
5. **Memory issues with large files**: Reduce batch size using `-b` option
6. **Transaction timeouts**: Consider processing files individually or reducing batch size
7. **MRC name parsing errors**: Verify MRC names follow "Name (123)" format in municipality files
8. **Municipality lookup failures**: Ensure municipality names in borough files match exactly with municipality table entries

### Known Data Issues

**MRC Name Mismatch**: The MRC "Des Chenaux" in the administrative CSV data corresponds to "Les Chenaux" in the geography data (mrc_s table). This discrepancy is automatically handled by the import tool with a special case query, but may affect manual data operations or custom queries. There is a special query in the code to update this special case automatically but future updates may fix the issue.

## Import Order Requirements

**CRITICAL**: Follow this import order to ensure proper data relationships:

1. **Geography data first** - Import administrative boundaries using [the geography import guide](import_quebec_municipalities_geography_README.md)
2. **Administrative CSV data** - Import CSV files in this order to avoid foreign key constraint failures:
    - **MRCs first** (no dependencies)
    - **Municipalities second** (depend on MRCs via `mrc_id` foreign key)
    - **Boroughs last** (depend on Municipalities via `municipality_id` foreign key)
3. **Geography linking** - Use `--link-geography` to automatically link administrative data with geography shapes

The tool enforces the CSV import order automatically when multiple files are provided. Geography linking is optional and can be done during CSV import (`--link-geography`) or manually afterward.
