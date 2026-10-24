# Address Integrator

This is an application used to integrate multiple sources of addresses and roads data.
Data sources include:

- Statistics Canada Open Database of Addresses (ODA)
- Property Assessment Roll (Rôle foncier du Québec)
- Référentiel québécois des adresses (RQA) — official provincial address points (GPKG)
- Odonymes officiels et désofficialisés (Québec) (Streets/Roads)
- Quebec Municipalities, MRCs, and Arrondissements (Répertoire des municipalités du Québec)
- OpenStreetMap (OSM)
- DGEQ addresses file (Directeur général des élections du Québec)
- Canada Post (Postes Canada)

## Street Name Components

Street names in Quebec are parsed into several components to enable proper normalization and comparison:

### Components of a Street Name

- **Generic**: The type of street (e.g., "Rue", "Avenue", "Boulevard", "Chemin")
- **Specific**: The distinctive part of the street name (e.g., "Pins" for "Rue des Pins", "Laurier", "Saint-Laurent"). Some would include the determinant but we do not.
- **Determinant**: Articles or prepositions that may precede the specific part (e.g., "de la", "du", "des") In french: "particule de liaison"
- **Orientation**: Direction indicators that typically appear at the end (e.g., "Nord", "Sud", "Est", "Ouest", "Nord-Ouest" ...) also called direction
- **Discriminator**: Additional qualifiers to distinguish similar streets within a municipality (around parentheses)
- **Number**: For numbered streets (e.g., "1" in "1re Avenue", "100" in "100e Rue")
- **Number Suffix**: The suffix following a number (e.g., "e" in "100e", "re" in "1re")

### Examples

1. "Boulevard Saint-Laurent Nord"

    - Generic: "Boulevard"
    - Specific: "Saint-Laurent"
    - Determinant: none
    - Orientation: "Nord"
    - Number: none
    - Number Suffix: none

2. "Rue de la Montagne"

    - Generic: "Rue"
    - Specific: "Montagne"
    - Determinant: "de la"
    - Orientation: none
    - Number: none
    - Number Suffix: none

3. "100e Avenue Ouest"

    - Generic: "Avenue"
    - Specific: none
    - Determinant: none
    - Orientation: "Ouest"
    - Number: 100
    - Number Suffix: "e"

4. "Route 132"
    - Generic: "Route"
    - Specific: "132"
    - Determinant: none
    - Orientation: none
    - Number: none (Note: "132" is treated as specific, not as a number)
    - Number Suffix: none

### Special Cases

- **Numbered Streets**: Streets with numbers like "1re Avenue" or "100e Rue" are parsed with the number and suffix separated from the generic part.
- **Highways**: Roads like "Route 132" or "Autoroute 20" keep the number as part of the specific name.
- **Determinants with Numbers**: In cases like "Rang des 21", the number remains part of the specific name when preceded by a determinant.

## Overview

The Address Integrator application collects, normalizes, and consolidates street/roads and address data from multiple authoritative sources to create a comprehensive and accurate address and street name database for Quebec. By integrating these diverse data sources, the application improves address validation, geocoding, and spatial analysis capabilities.

For detailed information about the data sources, normalization methodology, and validation processes, see the [Address Normalization Methodology](Methodology.md).

## Features

- Data import tools for each supported data source (except the property assessment roll, which must be imported separately)
- **Interactive Street Name Validation**: Command-line tool for validating and consolidating street names across multiple data sources with human oversight for ambiguous cases
- Normalization of road and street names with ability to correct/manually join data with different names for the same entity
- Normalization of address components across different formats with error detection
- **Street Name Component Parsing**: Advanced parsing of Quebec street names into semantic components (generic, specific, determinant, orientation, etc.)
- **Multi-Source Integration**: Consolidates street names from Property Registry, Quebec Odonyms, OpenStreetMap, Statistics Canada ODA, DGEQ, and the Référentiel québécois des adresses (RQA)
- Spatial analysis of address and road network data (in a future version)
- API for street names and address lookup (in a future version)

## Data Sources

### Statistics Canada Open Database of Addresses (ODA)

The [Open Database of Addresses](https://www.statcan.gc.ca/en/lode/databases/oda) is a publicly available dataset containing residential, commercial, and institutional addresses across Canada.

### Property Assessment Roll (Rôle foncier du Québec)

Contains property assessment information including addresses for properties in Quebec municipalities (no postal code). Available for free at [Données Québec](https://www.donneesquebec.ca/recherche/dataset/roles-d-evaluation-fonciere-du-quebec)

### Référentiel québécois des adresses (RQA)

Official provincial address-point database (MRNF), published monthly as a GPKG/CSV flat file on [Données Québec](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-des-adresses). Each row is a complete address with odonym components already split. Import with `import-rqa` after `yarn migrate:rqa`.

See [import_rqa_README.md](rust/backend/src/cli/import_rqa_README.md).

### Odonymes officiels et desofficialisés (Québec)

Official and former street names in Quebec, maintained by the [Commission de toponymie du Québec](https://toponymie.gouv.qc.ca/ct/accueil.aspx). For more information on how to use the uppercase or lowercase for prepositions inside street names (odonyms), see this [webpage](https://vitrinelinguistique.oqlf.gouv.qc.ca/21323/la-typographie/majuscules/emploi-de-la-majuscule-pour-des-types-de-denominations/majuscule-aux-noms-de-voies-de-communication)

### Quebec Municipalities, MRCs, and Arrondissements (Répertoire des municipalités du Québec)

Official directory of Quebec municipalities, regional county municipalities (MRCs), and arrondissements (boroughs), maintained by the [Ministère des Affaires municipales et de l'Habitation](https://www.quebec.ca/gouvernement/portrait-quebec/repertoire-municipalites). Available at [Données Québec](https://www.donneesquebec.ca/recherche/dataset/repertoire-des-municipalites-du-quebec).

The CSV files must be downloaded from the [Quebec government data portal](https://www.donneesquebec.ca/recherche/dataset/repertoire-des-municipalites-du-quebec):

- **Liste des municipalités** - Complete municipality information including contact details, elected officials, and administrative data
- **Liste des MRC_CM_Arg** - Regional county municipalities and metropolitan communities data
- **Liste des arrondissements** - Borough information for cities with arrondissement structure

### [OpenStreetMap](https://www.openstreetmap.org/) (OSM)

Crowd-sourced geographic database that includes road networks, address points, and other geographic features.

### Fichier d'adresses [Élections Québec (DGEQ)](https://www.electionsquebec.qc.ca/)

Address database maintained by the Quebec Directeur général des élections (not accessible to the public), includes residential and non-residential addresses, elector or not.

### [Canada Post (Postes Canada)](https://www.canadapost-postescanada.ca/)

Postal address data including postal codes and delivery points.

## Getting Started

### Prerequisites

- Node.js (v22+) and yarn
- PostgreSQL (v15+) with PostGIS extension
- Rust (latest stable version)
- Access to the data sources (some may require licensing)
- Git for version control

### Installation

1. Clone the repository

    ```
    git clone ssh://git@github.com/chairemobilite/address_integrator
    cd address_integrator
    ```

2. Install dependencies

    ```
    yarn
    ```

3. Set up environment variables

    ```
    cp .env.example .env
    ```

    Edit the `.env` file with your database credentials and other configuration

4. Compile

    ```
    yarn compile
    cd rust && cargo build --release
    ```

5. Run database migrations (it will setup db too)

    Note that the property assessment roll is not imported by this tool. It is loaded from a `pg_dump` with `yarn replace:propertyRegistry` (see below). RQA is imported with `import-rqa` after `yarn migrate:rqa`.

    ```
    yarn migrate
    ```

6. Test

    ```
    yarn test
    cd rust && cargo test
    ```

7. Import data sources

    See these README files for detailed import instructions:

    - [Import Statistics Canada Open Database of Addresses](rust/backend/src/cli/import_stat_can_oda_README.md)
    - [Import Odonymes officiels et désofficialisés (Québec)](rust/backend/src/cli/import_quebec_odonyms_README.md): `yarn import:quebecOdonyms` (downloads the latest CSV files and replaces the tables)
    - After each source import, `yarn report:combined:orphanSourceLinks` lists combined links to source identifiers that no longer exist (combined tables have no foreign keys to the replaceable source tables)
    - [Import Quebec administrative boundaries (regions, MRCs, municipalities, arrondissements, etc.)](backend/src/db/quebecMunicipalities/README.md): `yarn import:quebecMunicipalities:boundaries`
    - [Import DGEQ Addresses](rust/backend/src/cli/import_dgeq_README.md)
    - [Import OSM Streets and addresses](rust/backend/src/cli/import_osm_README.md)
    - [Import RQA](rust/backend/src/cli/import_rqa_README.md)

    **Note**: Property Assessment Roll requires separate setup. To load or replace the property registry schema (`DB_PROPERTY_REGISTRY_SCHEMA`) with a newer plain-SQL `pg_dump` (requires `psql` in `PATH`, ex: with Postgres.app on macOS):

    ```
    export PATH=/Applications/Postgres.app/Contents/Versions/latest/bin:$PATH
    yarn replace:propertyRegistry /path/to/property_registry_quebec_YYYY_*.sql
    ```

    The dump is the source of truth: column differences are only reported as warnings. The previous schema is kept as `<schema>_old_<timestamp>` until you drop it manually.

## Usage

### Street Name Parsing System

The core of the address normalization system is the advanced street name parsing engine that breaks Quebec street names into semantic components:

- **Generic**: Street type (Rue, Avenue, Boulevard)
- **Specific**: Main identifier (Saint-Laurent, Montagne)
- **Determinant**: French prepositions (de la, du, des)
- **Orientation**: Directions (Nord, Sud, Est, Ouest)
- **Discriminator**: Qualifiers for disambiguation
- **Number/Suffix**: For numbered streets (1re, 100e)

Each component is normalized for consistent comparison and matching across data sources.

### Street Name Validation

After importing data sources, you can validate and consolidate street names using the interactive CLI tool:

```bash
# From the rust/backend directory
cd rust/backend
cargo run --bin street-validator
```

This tool provides:

- Interactive municipality selection
- Multi-source street name comparison
- Smart similarity detection with component-level analysis
- Various validation actions (keep, replace, add alternate, edit, ignore, etc.)
- Support for proposed/under-construction streets
- Comprehensive audit trails with validation history

For detailed usage instructions, see the [Street Name Validation CLI README](rust/backend/src/cli/street_validator_README.md).

### CLI Tools Reference

| Tool                           | Purpose                                           | Example Usage                                                        |
| ------------------------------ | ------------------------------------------------- | -------------------------------------------------------------------- |
| `street-validator`             | Interactive street name validation across sources | `cargo run --bin street-validator --municipality-code 66023`         |
| `parse-street`                 | Parse individual street names into components     | `cargo run --bin parse-street -- --street "Rue de la Montagne Nord"` |
| `import-quebec-odonyms`        | Import official street names                      | `cargo run --bin import-quebec-odonyms`                              |
| `import-stat-can-oda`          | Import Statistics Canada addresses                | `cargo run --bin import-stat-can-oda`                                |
| `import-dgeq`                  | Import electoral addresses                        | `cargo run --bin import-dgeq`                                        |
| `import-osm`                   | Import OpenStreetMap data                         | `cargo run --bin import-osm`                                         |
| `import-rqa`                   | Import RQA address points from GPKG               | `cargo run --bin import-rqa -- --file RQA.gpkg --truncate --yes`     |
| `address-validator`            | Match unique addresses after streets are kept     | `cargo run --bin address-validator -- --municipality-code 1023`      |
| `report-qo-renamed-streets`    | CSV of combined streets with a desofficialized name (renamed) | `cargo run --bin report-qo-renamed-streets > renamed.csv` |

All CLI tools are located in `rust/backend/src/cli/` with corresponding README files for detailed documentation.

### Database Migrations

The project uses a TypeScript-based migration system:

```bash
# Run all migrations
yarn migrate

# Check migration status
yarn migrate:status

# Rollback last migration
yarn migrate:rollback
```

To run tests, you also must run

```bash
# Run all migrations
yarn migrate:test
```

**Migration Files Location**: `backend/src/db/*/migrations/`

- Each data source has its own schema and migration directory
- Migrations are numbered sequentially (YYYY_NNN_description.ts)
- Foreign key relationships link data across schemas

### Typical Workflow

1. **Import Base Data**: Start with municipalities and official street names
2. **Import Address Sources**: Load data from Property Registry, DGEQ, OSM, etc.
3. **Run Validation**: Use the street validator CLI to resolve conflicts
4. **Quality Assurance**: Review ignored streets, errors, and missing discriminators
5. **Export Results**: Generate standardized address databases

The validation process creates a comprehensive audit trail of all decisions, enabling reproducible address standardization across Quebec municipalities.
