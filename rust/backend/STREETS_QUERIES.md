# Street Data Queries

This document describes the SQL queries and Rust functions for fetching street data from multiple sources in the Quebec address normalization project.

## Overview

The street queries module (`rust/backend/src/db/streets/queries.rs`) provides comprehensive functionality to fetch and search street data from three primary sources:

1. **OpenStreetMap (OSM)** - Community-contributed street and address data
2. **Quebec Official Odonyms** - Official street names from the Quebec government
3. **Adresses Quebec** - Official provincial roads and address database

## Data Sources

### OpenStreetMap Streets
- **Table**: `openstreetmap_streets`
- **Type**: `OsmStreetWithId` (wraps `DbOpenStreetMapStreetRecordGeogAsText`)
- **Key Fields**: 
  - `name`, `official_name`, `alt_name` - Various name variants
  - `highway` - Road classification (residential, primary, etc.)
  - `geog` - Geographic geometry as WKT text
  - Localized names in multiple languages

### Quebec Official Odonyms
- **Table**: `quebec_official_odonyms`
- **Type**: `DbOfficialOdonymRecord`
- **Key Fields**:
  - `name` - Official street name
  - `municipality` - Municipality name
  - `geographic_code` - Municipality code
  - `generic_part`, `specific_part` - Street name components
  - `decision_date`, `publication_date` - Official dates

### Quebec Desofficialized Odonyms
- **Table**: `quebec_desofficialized_odonyms`
- **Type**: `DbDesofficializedOdonymRecord`
- **Key Fields**:
  - `former_official_name` - Previous official name
  - `official_name` - Current official name
  - `municipality` - Municipality name
  - `geographic_code` - Municipality code

### Adresses Quebec Routes
- **Table**: `aq_geo_aq_routes`
- **Type**: `DbAdressesQuebecRouteRecordGeogAsText`
- **Key Fields**:
  - `gaodogener`, `gaodospeci` - Left side street name components
  - `drodogener`, `drodospeci` - Right side street name components
  - `gamunnom`, `drmunnom` - Municipality names (left/right)
  - `clsrte` - Road classification
  - `geog` - Geographic geometry as WKT text

## Available Functions

### Individual Source Queries

```rust
// Fetch OSM streets
pub async fn fetch_osm_streets(
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<OsmStreetWithId>>

// Fetch Quebec official odonyms
pub async fn fetch_quebec_official_odonyms(
    municipality_code: Option<i32>,
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbOfficialOdonymRecord>>

// Fetch Quebec desofficialized odonyms
pub async fn fetch_quebec_desofficialized_odonyms(
    municipality_code: Option<i32>,
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbDesofficializedOdonymRecord>>

// Fetch Adresses Quebec routes
pub async fn fetch_adresses_quebec_routes(
    municipality_name: Option<&str>,
    limit: Option<i64>,
) -> Result<Vec<DbAdressesQuebecRouteRecordGeogAsText>>
```

### Combined Queries

```rust
// Fetch data from all sources
pub async fn fetch_combined_street_data(
    municipality_name: Option<&str>,
    municipality_code: Option<i32>,
    limit: Option<i64>,
) -> Result<CombinedStreetData>

// Search by street name across all sources
pub async fn search_streets_by_name(
    street_name: &str,
    municipality_name: Option<&str>,
    municipality_code: Option<i32>,
    limit: Option<i64>,
) -> Result<CombinedStreetData>
```

## CLI Usage

The project includes a command-line tool for querying street data:

```bash
# Build the CLI tool
cargo build --bin fetch-streets

# Basic usage - fetch all streets (limited to 100)
./target/debug/fetch-streets

# Search for specific street names
./target/debug/fetch-streets --search "Saint-Laurent"

# Filter by municipality
./target/debug/fetch-streets --municipality "Montreal" --limit 50

# Filter by municipality code (for Quebec Odonyms)
./target/debug/fetch-streets --municipality-code 66023 --limit 20

# Different output formats
./target/debug/fetch-streets --output json > streets.json
./target/debug/fetch-streets --output detailed
./target/debug/fetch-streets --output summary  # default

# Combined filters
./target/debug/fetch-streets \
  --search "Sherbrooke" \
  --municipality "Montreal" \
  --limit 10 \
  --output detailed
```

### CLI Options

- `--municipality, -m`: Filter by municipality name (partial match)
- `--municipality-code, -c`: Filter by municipality code (exact match, Quebec Odonyms only)
- `--search, -s`: Search for streets containing the specified name
- `--limit, -l`: Limit number of results (default: 100)
- `--output, -o`: Output format - `summary`, `detailed`, or `json`

## Environment Variables

Configure database connections using these environment variables:

### OpenStreetMap Database
```bash
DB_OPENSTREETMAP_HOST=localhost
DB_OPENSTREETMAP_PORT=5432
DB_OPENSTREETMAP_USER=postgres
DB_OPENSTREETMAP_PASSWORD=password
DB_OPENSTREETMAP_NAME=osm_db
DB_OPENSTREETMAP_SCHEMA=public
DB_OPENSTREETMAP_TABLE_STREETS=openstreetmap_streets
DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS=openstreetmap_localized_tags
```

### Quebec Odonyms Database
```bash
DB_QUEBEC_ODONYMS_HOST=localhost
DB_QUEBEC_ODONYMS_PORT=5432
DB_QUEBEC_ODONYMS_USER=postgres
DB_QUEBEC_ODONYMS_PASSWORD=password
DB_QUEBEC_ODONYMS_NAME=quebec_db
DB_QUEBEC_ODONYMS_SCHEMA=public
DB_QUEBEC_ODONYMS_TABLE_OFFICIAL=quebec_official_odonyms
DB_QUEBEC_ODONYMS_TABLE_DESOFFICIALIZED=quebec_desofficialized_odonyms
```

### Adresses Quebec Database
```bash
DB_ADRESSES_QUEBEC_HOST=localhost
DB_ADRESSES_QUEBEC_PORT=5432
DB_ADRESSES_QUEBEC_USER=postgres
DB_ADRESSES_QUEBEC_PASSWORD=password
DB_ADRESSES_QUEBEC_NAME=aq_db
DB_ADRESSES_QUEBEC_SCHEMA=aq_2024
DB_ADRESSES_QUEBEC_TABLE_ROUTES=aq_geo_aq_routes
```

## Example Usage in Code

```rust
use backend::db::streets::queries::{fetch_combined_street_data, search_streets_by_name};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Search for streets named "Saint-Laurent" in Montreal
    let results = search_streets_by_name(
        "Saint-Laurent",
        Some("Montreal"),
        None,
        Some(10)
    ).await?;

    println!("Found {} OSM streets", results.osm_streets.len());
    println!("Found {} official odonyms", results.quebec_official_odonyms.len());
    println!("Found {} AQ routes", results.adresses_quebec_routes.len());

    // Access street data
    for street in &results.osm_streets {
        println!("OSM Street: {} ({})", 
            street.street.base.name.as_deref().unwrap_or("Unnamed"),
            street.street.base.highway.as_deref().unwrap_or("unknown")
        );
    }

    for odonym in &results.quebec_official_odonyms {
        println!("Official: {} in {}", 
            odonym.name,
            odonym.municipality
        );
    }

    Ok(())
}
```

## SQL Query Examples

The functions generate SQL queries like these:

### OSM Streets Query
```sql
SELECT 
    id, osm_id, element_type, element_id, highway,
    name, name_left, name_right, int_name, loc_name, nat_name,
    official_name, old_name, ref_name, reg_name, short_name,
    sorting_name, alt_name, nickname, proposed_name,
    ST_AsText(geog::geometry) as geog
FROM openstreetmap_streets
WHERE highway IS NOT NULL 
  AND (name ILIKE '%Montreal%' OR official_name ILIKE '%Montreal%')
ORDER BY name
LIMIT 100;
```

### Quebec Official Odonyms Query
```sql
SELECT 
    id, name, mtq_number, entity_type, geographic_code,
    municipality, designation, geographic_code_before_merger,
    municipality_before_merger, designation_before_merger,
    decision_date, publication_date, linguistic_origin,
    specific_part, generic_part, gender, created_at, updated_at
FROM quebec_official_odonyms
WHERE geographic_code = 66023
  AND municipality ILIKE '%Montreal%'
ORDER BY name
LIMIT 100;
```

### Adresses Quebec Routes Query
```sql
SELECT 
    ogc_fid, idrte, version, norte, clsrte, clsfnction, caractrte,
    gamunnom, drmunnom, gaarrnom, drarrnom, gaodogener, gaodoparti,
    gaodospeci, gaodoorien, gaodoreclg, gaododiscr, gaodotopos,
    drodogener, drodoparti, drodospeci, drodoorien, drodoreclg,
    drododiscr, drodotopos, gaparite, drparite, gaminadr, gaminsuf,
    gamaxadr, gamaxsuf, drminadr, drminsuf, drmaxadr, drmaxsuf,
    gestion, producteur, idproduct, qualif,
    ST_AsText(geog::geometry) as geog
FROM aq_geo_aq_routes
WHERE (gamunnom ILIKE '%Montreal%' OR drmunnom ILIKE '%Montreal%')
ORDER BY gaodogener, gaodospeci
LIMIT 100;
```

## Performance Considerations

- All queries include proper indexing on name fields and geographic codes
- Geographic data is returned as WKT text to avoid binary parsing overhead
- Concurrent execution using `tokio::try_join!` for combined queries
- Connection pooling with configurable pool sizes
- ILIKE queries for case-insensitive partial matching

## Testing

Run the tests with:

```bash
cargo test --lib db::streets::queries
```

Note: Tests require proper database setup and configuration. 