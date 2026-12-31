# OpenStreetMap Import Tool

A command-line tool to import OpenStreetMap (OSM) data for streets and addresses into the database using the Overpass API.

## Prerequisites

- Rust and Cargo installed
- Database connection configured in `.env` in root directory (rust/../.env)
- Internet connection to access the Overpass API

## Building the Tool

```bash
cargo build --release
```

## Usage

After building, you can run the tool using:

```bash
cargo run --bin import-osm -- --relation-id 123456
```

Or directly after installation:

```bash
./target/release/import-osm --relation-id 123456
```

## Options

- `--relation-id <id>`: OSM relation ID to import (e.g., municipality boundary relation)
- `--municipality-code <code>`: Municipality code to import. The streets and the addresses are downloaded by the municipal boundary of our database (Données Québec), not by the OSM `admin_level=8` boundary. Each way is kept in the municipality containing at least half of its length, and each address if its point is within the exact boundary
- `--geojson-polygon-file <file>`: Path to a GeoJSON file containing a polygon for the area to import
- `--streets`: Import streets data
- `--addresses`: Import addresses data
- `--buildings`: Replace the buildings of the municipality (with `--municipality-code`), with the number of entrance nodes on their outline; each building is kept in the municipality containing the mean of its outline points. Not run with `--dry-run`
- The streets, addresses and buildings are each deleted only when imported: `--addresses` alone keeps the streets
- `--batch-size <number>`: Number of records to insert in a batch (default: 1000)
- `--dry-run`: Run without inserting data into the database
- `--truncate`: With `--municipality-code`, delete the existing data of the municipality without asking; otherwise truncate the tables before inserting data: the validation interface then waits for them until the end of the import, do not use it meanwhile
- `--yes`, `-y`: Confirm the deletion of the existing data of the municipality without prompting (required when not run in a terminal)
- `--skip-db`: Skip all database operations (useful for testing API requests)
- `--output-file <path>`: Output file for downloaded OSM data (optional)
- `--timeout <seconds>`: Timeout in seconds for Overpass API requests (default: 120)

## Environment Variables

The tool looks for the following environment variables:

- `DATABASE_URL`: Full PostgreSQL connection string
- `OVERPASS_API_URL`: Custom Overpass API endpoint (defaults to https://overpass-api.de/api/interpreter)
- Or individual connection parameters:
    - `DB_OPENSTREETMAP_SCHEMA`: Database schema
    - `DB_OPENSTREETMAP_TABLE_STREETS`: Default table name for streets
    - `DB_OPENSTREETMAP_TABLE_ADDRESSES`: Default table name for addresses
    - `DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS`: Default table name for localized tags

## Examples

Import streets data for a specific OSM relation:

```bash
cargo run --bin import-osm -- --relation-id 123456 --streets
```

Import streets for a municipality by code:

```bash
cargo run --bin import-osm -- --municipality-code 66023 --streets
```

Import data for a custom area defined by a GeoJSON polygon:

```bash
cargo run --bin import-osm -- --geojson-polygon-file ./data/my_area.geojson --streets --addresses
```

Dry run (validate without inserting):

```bash
cargo run --bin import-osm -- --relation-id 123456 --dry-run
```

Save raw OSM data to files:

```bash
cargo run --bin import-osm -- --relation-id 123456 --output-file ./data/osm_data
```

Custom batch size and timeout:

```bash
cargo run --bin import-osm -- --relation-id 123456 --batch-size 500 --timeout 240
```

Truncate tables before importing:

```bash
cargo run --bin import-osm -- --relation-id 123456 --truncate
```

## Database Structure

### Streets Table

The OpenStreetMap streets table stores information about streets and roads from OSM with the following columns:

- `osm_id`: Unique OSM identifier (typically way/\*)
- `element_type`: Type of OSM element (way, node, relation)
- `element_id`: Numeric ID of the OSM element
- `highway`: OSM highway classification
- `name`: Primary street name
- `name_left`: Name used on the left side of the street
- `name_right`: Name used on the right side of the street
- `int_name`: International name
- `loc_name`: Local name
- `nat_name`: National name
- `official_name`: Official name, e.g. the RQRR odonym with its discriminator
- `old_name`: Historical name
- `ref_name`: Unique name in an external system
- `reg_name`: Regional name
- `short_name`: Abbreviated name
- `sorting_name`: Name used for sorting
- `alt_name`: Alternative name
- `nickname`: Informal name
- `proposed_name`: Proposed name (`proposed:name`, or `proposed_name` when absent)
- `full_name`: Full name
- `bridge_name`: Name of the bridge (`bridge:name`)
- `tunnel_name`: Name of the tunnel (`tunnel:name`)
- `ref`: Route number, e.g. `344` for `Route 344`
- `geog`: Way geometry (LineString), compared with the RQRR road segments
- `oneway`: Traffic direction: 1 in the way direction, -1 against it, 0 for two-way streets

These are the name keys of the [OSM wiki Names page](https://wiki.openstreetmap.org/wiki/Names).
Their translations (any tag with a 2-letter language suffix, e.g. `name:fr`, `old_name:en`,
`bridge:name:fr`) are stored in the localized tags table.

### Addresses Table

The OpenStreetMap addresses table stores the OSM nodes, ways and relations with an `addr:housenumber`, at the node point or at the center of the way or relation, with the following columns:

- `osm_id`: Unique OSM identifier (`node/*`, `way/*` or `relation/*`)
- `element_type`: Type of OSM element (node, way or relation)
- `element_id`: Numeric ID of the OSM element
- `entrance`: Entrance tag value, set when the address is on a building entrance
- `routing_entrance`: Routing entrance tag value
- `housenumber`: House number
- `unit`: Unit number
- `flats`: Apartment or unit range
- `street`: Street name
- `city`: City name
- `borough`: Borough name
- `province`: Province name
- `country`: Country name
- `postcode`: Postal code
- `state`: State or province
- `suburb`: Suburb or neighborhood
- `district`: District name
- `full`: Full address
- `floor`: Floor number
- `door`: Door identifier
- `block`: Block identifier
- `place`: Place name
- `hamlet`: Hamlet name
- `neighbourhood`: Neighbourhood name
- `quarter`: Quarter name
- `subdistrict`: Subdistrict name
- `plot`: Plot identifier
- `block_number`: Block number
- `geog`: Geography in WKT format (POINT)

### Buildings Table

The OpenStreetMap buildings table stores the building ways (`building=*`) of the municipality. An address within a building having an entrance is placed on the entrance in the iD editor; otherwise it is added as a node.

- `osm_id`: Unique OSM identifier (`way/*`)
- `element_type`: Type of OSM element (way)
- `element_id`: Numeric ID of the way
- `municipality_code`: Municipality containing the building
- `building`: Value of the `building` tag
- `entrance_count`: Nodes of the outline tagged `entrance` or `routing:entrance`
- `geog`: Outline (MultiPolygon)

### Localized Tags Table

The localized tags table stores language-specific name variants for streets:

- `id`: Primary key
- `street_id`: Foreign key to the streets table
- `language`: ISO 639-1 language code (e.g., "fr", "en")
- `tag`: Tag type (currently only "name" is extracted)
- `value`: The name value in the specific language
- `created_at`: Timestamp when the record was created
- `updated_at`: Timestamp when the record was last updated

## Notes

- The tool uses the Overpass API to query OpenStreetMap data.
- Language-specific street names (e.g., "name:fr", "name:en") are automatically extracted and stored in the localized tags table.
- When querying by municipality code, the tool assumes Quebec municipalities by default.
- The importer is optimized for batch processing to reduce database load.
- Progress tracking is provided during the import process.
- A summary file is created after the import with statistics.
- The tool handles database connection errors and provides useful diagnostics.
- The default timeout for Overpass API requests is 120 seconds, which may need to be increased for large areas.
- Geography data is stored in PostGIS format for efficient spatial queries.
- Multiple housenumbers and units are handled intelligently to create appropriate address records.
