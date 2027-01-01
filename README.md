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

## Street Name Components

Street names in Quebec are parsed into several components to enable proper normalization and comparison:

### Components of a Street Name

- **Generic**: The type of street (e.g., "Rue", "Avenue", "Boulevard", "Chemin")
- **Specific**: The distinctive part of the street name (e.g., "Pins" for "Rue des Pins", "Laurier", "Saint-Laurent"). Some would include the determinant but we do not.
- **Determinant**: Articles or prepositions that may precede the specific part (e.g., "de la", "du", "des") Called "particule" (or "particule de liaison") in the Quebec government street naming and addressing guide, shown as "Particule" in the interface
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

For detailed information about the data sources, normalization methodology, and validation processes, see the [Address Normalization Methodology](Methodology-Addresses.md).

## Features

- Data import tools for each supported data source (except the property assessment roll, which must be imported separately)
- **Interactive Street Name Validation**: Command-line tool for validating and consolidating street names across multiple data sources with human oversight for ambiguous cases
- Normalization of road and street names with ability to correct/manually join data with different names for the same entity
- Normalization of address components across different formats with error detection
- **Street Name Component Parsing**: Advanced parsing of Quebec street names into semantic components (generic, specific, determinant, orientation, etc.)
- **Multi-Source Integration**: Consolidates street names from Property Registry, Quebec Odonyms, OpenStreetMap, Statistics Canada ODA, DGEQ, and the Référentiel québécois des adresses (RQA)
- Spatial analysis of address and road network data (in a future version)
- Socket.IO API (`api-server`) for the web validation UI (`frontend/`)

## Data Sources

### Statistics Canada Open Database of Addresses (ODA)

The [Open Database of Addresses](https://www.statcan.gc.ca/en/lode/databases/oda) is a publicly available dataset containing residential, commercial, and institutional addresses across Canada.

### Property Assessment Roll (Rôle foncier du Québec)

Contains property assessment information including addresses for properties in Quebec municipalities (no postal code). Available for free at [Données Québec](https://www.donneesquebec.ca/recherche/dataset/roles-d-evaluation-fonciere-du-quebec)

### Quebec Cadastre (optional)

The lots and their owners help to place the property registry points on the doors, in the [address validation in iD](#address-validation-in-id). The other tools do not use them.

**These data are licensed and name the owners. They stay in the local database: never publish them, commit them, nor copy them to OSM.**

They are read from two tables, set by the `DB_CADASTRE_*` variables of `.env`:

- `DB_CADASTRE_TABLE_LOTS`, the most recent lots: `no_lot` (lot number) and `shape` (MultiPolygon, SRID 4326)
- `DB_CADASTRE_FORMER_TABLE_LOTS`, the last lots with their owners: the same columns, and `proprios` (names separated by `|`). It can be missing. A lot with a new number gets the owners of the former lots it replaces.

Each table needs an index on `no_lot` and a GiST index on `shape`. Without the first table, the lots are not shown.

### Référentiel québécois des adresses (RQA)

Official provincial address-point database (MRNF), published monthly as a GPKG/CSV flat file on [Données Québec](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-des-adresses). Each row is a complete address with odonym components already split. `yarn update:rqa` (after `yarn migrate:rqa`) downloads the published version when it is a new one, replaces the addresses and adds the version to the history of the addresses: when each one appeared, until when it was in the RQA, and what changed in it.

See [import_rqa_README.md](rust/backend/src/cli/import_rqa_README.md).

### Référentiel québécois du réseau routier (RQRR)

Official provincial road network (MRNF), published monthly as a GPKG on [Données Québec](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-du-reseau-routier). Each road segment has an odonym and a municipality on each side, which shows where a street changes name or crosses a municipality limit, and locates streets with a discriminator. `yarn import:rqrr` (after `yarn migrate:rqrr`) downloads it and replaces the road segments table (geometry, keys, odonym/municipality, traffic rule, speed limit and structure attributes). Links with the RQA: `identifiant_unique_reseau_routier` = RQA `identifiant_reseau_routier`, and `seqodo_gauche`/`seqodo_droite` = RQA `seqodo`. The `seqodo` is the MRNF odonym key, not the Commission de toponymie odonym id.

### Odonymes officiels et desofficialisés (Québec)

Official and former street names in Quebec, maintained by the [Commission de toponymie du Québec](https://toponymie.gouv.qc.ca/ct/accueil.aspx). For more information on how to use the uppercase or lowercase for prepositions inside street names (odonyms), see this [webpage](https://vitrinelinguistique.oqlf.gouv.qc.ca/21323/la-typographie/majuscules/emploi-de-la-majuscule-pour-des-types-de-denominations/majuscule-aux-noms-de-voies-de-communication)

Datasets on Données Québec: [odonymes officiels](https://www.donneesquebec.ca/recherche/dataset/odonymes-officiels) and [odonymes désofficialisés](https://www.donneesquebec.ca/recherche/dataset/odonymes-desofficialises). `yarn import:quebecOdonyms` downloads both and replaces the tables. Desofficialized odonyms link each former name (`Identifiant`) to its current official name (`Identifiant_du_nom_officiel`), which `report-qo-renamed-streets` uses to list renamed combined streets.

### Toponymes désofficialisés (Toponymie Québec)

Former official toponyms of the Commission de toponymie, on Données Québec: [toponymes désofficialisés](https://www.donneesquebec.ca/recherche/dataset/toponymes-desofficialises). `yarn import:quebecToponyms` (after `yarn migrate:quebecToponyms`) downloads the latest CSV file and replaces the table. Only the former municipalities (entity types starting with « Municipalité », except the regional county municipalities) are used, for the official spelling of the discriminators suggested when splitting a street. Their coordinates are not used: the former municipalities of a merged municipality all have the point of the current one.

#### Discriminators in Quebec odonyms

Counts from the October 2026 files (118 026 official odonyms).

**Discriminators in parentheses in the odonym name** (all in Montréal, abbreviations only, never the full names):

| Discriminator | Former municipality  | Odonyms | Example                                            |
| ------------- | -------------------- | ------: | -------------------------------------------------- |
| `P.-a.-T.`    | Pointe-aux-Trembles  |      82 | `1re Avenue (P.-a.-T.)`, `Beaudry (P.-a.-T.), Rue` |
| `R.-d.-P.`    | Rivière-des-Prairies |      58 | `1re Rue (R.-d.-P.)`                               |

These two were annexed to Montréal before the 2002 mergers (1982 and 1963), so their `Municipalite_avant_fusion` is `Montréal` and cannot distinguish them. The discriminator is at the end of numbered streets and inside the specific part of named streets.

**Former municipality fields** (other merged municipalities such as Saguenay, Longueuil or Les Îles-de-la-Madeleine have no parentheses, only these fields; Laval, merged in 1965, has none: all its 2 702 odonyms have an empty former municipality):

| Original CSV field               | Imported column              |
| -------------------------------- | ---------------------------- |
| `Municipalite_avant_fusion`      | `municipality_before_merger` |
| `Code_geographique_avant_fusion` | `code_int_before_merger`     |
| `Designation_avant_fusion`       | `designation_before_merger`  |

The validator adds the former municipality in parentheses when the same name appears more than once in a municipality, which matches the RQA `discriminant_odonyme` values (ex: Lachine, LaSalle, Chicoutimi, L'Étang-du-Nord).

**RQA discriminators compared with Quebec odonyms**, for merged municipalities (RQA: distinct streets with this `discriminant_odonyme`; Quebec odonyms: official odonyms with this former municipality, or with this discriminator in parentheses):

| Municipality             | Code  | RQA discriminator                                      | RQA streets | Quebec odonyms               |
| ------------------------ | ----- | ------------------------------------------------------ | ----------: | ---------------------------- |
| Montréal                 | 66023 | P.-a.-T.                                               |          84 | 82 (in parentheses)          |
| Montréal                 | 66023 | R.-d.-P.                                               |          55 | 58 (in parentheses)          |
| Montréal                 | 66023 | Montréal                                               |          48 | 2 454                        |
| Montréal                 | 66023 | Lachine                                                |          34 | 177                          |
| Montréal                 | 66023 | LaSalle                                                |          26 | 303                          |
| Montréal                 | 66023 | Roxboro                                                |          15 | 56                           |
| Montréal                 | 66023 | L'Île-Bizard                                           |          14 | 195                          |
| Montréal                 | 66023 | Saint-Laurent                                          |          11 | 417                          |
| Montréal                 | 66023 | Pierrefonds                                            |           9 | 508                          |
| Montréal                 | 66023 | Verdun                                                 |           9 | 150                          |
| Montréal                 | 66023 | Ste-Geneviève                                          |           6 | 44 (`Sainte-Geneviève`)      |
| Montréal                 | 66023 | Outremont                                              |           1 | 71                           |
| Montréal                 | 66023 | Saint-Léonard                                          |           1 | 381                          |
| Saguenay                 | 94068 | Chicoutimi                                             |          14 | 873                          |
| Saguenay                 | 94068 | Jonquière                                              |          11 | 644                          |
| Saguenay                 | 94068 | La Baie                                                |          11 | 257                          |
| Saguenay                 | 94068 | Laterrière                                             |           8 | 85                           |
| Saguenay                 | 94068 | Lac-Kénogami                                           |           5 | 107                          |
| Saguenay                 | 94068 | Shipshaw                                               |           4 | 88                           |
| Longueuil                | 58227 | Longueuil                                              |           3 | 620                          |
| Longueuil                | 58227 | Greenfield Park                                        |           1 | 139                          |
| Longueuil                | 58227 | Saint-Hubert                                           |           1 | 523                          |
| Longueuil                | 58227 | Lemoyne                                                |           1 | 0                            |
| Les Îles-de-la-Madeleine | 1023  | L'Étang-du-Nord                                        |          14 | 82                           |
| Les Îles-de-la-Madeleine | 1023  | Havre-Aubert                                           |          12 | 63 (`L'Île-du-Havre-Aubert`) |
| Les Îles-de-la-Madeleine | 1023  | Havre-aux-Maisons                                      |          11 | 48                           |
| Les Îles-de-la-Madeleine | 1023  | Fatima                                                 |           8 | 56                           |
| Les Îles-de-la-Madeleine | 1023  | Cap-aux-Meules                                         |           8 | 47                           |
| Les Îles-de-la-Madeleine | 1023  | Grande-Entrée                                          |           5 | 13                           |
| Laval                    | 65005 | Laval-Ouest                                            |           5 | 0                            |
| Laval                    | 65005 | Chomedey                                               |           4 | 0                            |
| Laval                    | 65005 | Fabreville                                             |           4 | 0                            |
| Laval                    | 65005 | Sainte-Rose                                            |           3 | 0                            |
| Laval                    | 65005 | Laval-des-Rapides                                      |           2 | 0                            |
| Laval                    | 65005 | Auteuil, Duvernay, Laval-sur-le-Lac, Pont-Viau, Vimont |      1 each | 0                            |

The RQA uses the discriminator only for streets whose name is really duplicated, hence the smaller counts. Its spelling can differ from Quebec odonyms (`Ste-Geneviève`, `Havre-Aubert`). The RQA also has about 50 other discriminators in smaller municipalities, mostly local sectors (ex: Shamrock in Rawdon, Clova in La Tuque) and a few noisy values (`km 200`, `cam`, `Campus`, `Saint-Évartiste`).

**Laval**: Quebec odonyms have a single odonym per name for the whole city (ex: one `Laurentides, Boulevard des`, one `Curé-Labelle, Boulevard`, only `Dagenais Est` and `Dagenais Ouest`), and some numbered streets are not official at all (4e Rue, 8e Rue, 45e Avenue). The RQA splits these streets by former municipality, which allows the same civic number on the same street name. The RQA is therefore the only source of Laval discriminators:

| Street (RQA)                   | RQA discriminators                       |
| ------------------------------ | ---------------------------------------- |
| Boulevard des Laurentides      | Auteuil, Chomedey, Pont-Viau, Vimont     |
| Boulevard Curé-Labelle         | Chomedey, Fabreville, Sainte-Rose        |
| Boulevard Sainte-Rose          | Fabreville, Laval-Ouest, Sainte-Rose     |
| Boulevard Dagenais Ouest       | Fabreville, Laval-Ouest, Sainte-Rose     |
| 4e Rue, 8e Rue                 | Chomedey, Laval-des-Rapides, Laval-Ouest |
| 45e Avenue                     | Fabreville, Laval-Ouest                  |
| Rue des Cèdres, Rue les Cèdres | Duvernay, Laval-sur-le-Lac               |

All 23 Laval RQA streets with a discriminator have `odonyme_officiel_ctop = 'D'`. Across Quebec, this RQA field is `O` for 5 046 239 addresses, `N` for 180 137 and `D` for 108 859. `D` probably means that the name differs from the official odonym because a discriminator was added (to be confirmed in the RQA documentation). The former municipality of duplicated civic numbers can be checked with the administrative boundaries.

`N` marks names used in addresses but not official for the Commission de toponymie (6 764 RQA odonyms), ex: `Boulevard Céline-Dion` in Charlemagne (60005), absent from Quebec odonyms, while Canada Post addresses use it. The RQA, the RQRR (`odonyme_officiel_ctop_gauche/droite`, with `numero_route` when the street is also a numbered route) and the "Odonymes et renvois" CSV of the RQRR dataset are therefore a directory of these non-official address names, without querying Canada Post.

**Names appearing more than once in the same municipality:**

| Case                                                                               | Names | Odonyms |
| ---------------------------------------------------------------------------------- | ----: | ------: |
| Total                                                                              |   757 |   1 724 |
| Distinguished by former municipality                                               |   732 |         |
| No former municipality (ambiguous, to check with boundaries and source geometries) |    23 |         |

**Montréal (66023) odonyms by former municipality:**

| Former municipality                                  | Code  | Odonyms |
| ---------------------------------------------------- | ----- | ------: |
| Montréal (including the 140 `P.-a.-T.` / `R.-d.-P.`) | 66025 |   2 454 |
| Pierrefonds                                          | 66130 |     508 |
| Saint-Laurent                                        | 66075 |     417 |
| Saint-Léonard                                        | 66015 |     381 |
| LaSalle                                              | 66040 |     303 |
| Anjou                                                | 66010 |     213 |
| Montréal-Nord                                        | 66020 |     201 |
| L'Île-Bizard                                         | 66150 |     195 |
| Lachine                                              | 66057 |     177 |
| Verdun                                               | 66035 |     150 |
| Outremont                                            | 66065 |      71 |
| Roxboro                                              | 66145 |      56 |
| Sainte-Geneviève                                     | 66135 |      44 |
| (none)                                               |       |      17 |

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

## Getting Started

### Prerequisites

- Node.js (v22+) with Corepack enabled (`corepack enable`), which provides the Yarn version pinned in `package.json` (`packageManager`)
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

    Note that the property assessment roll is not imported by this tool. It is loaded from a `pg_dump` with `yarn replace:propertyRegistry` (see below). RQA is imported with `yarn update:rqa` after `yarn migrate:rqa`.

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
    - Import Toponymes désofficialisés (Toponymie Québec): `yarn import:quebecToponyms` (downloads the latest CSV file and replaces the table)
    - After each source import, `yarn report:combined:orphanSourceLinks` lists combined links to source identifiers that no longer exist (combined tables have no foreign keys to the replaceable source tables)
    - `yarn report:combined:actionTimings` gives the mean, median, minimum and maximum durations per item of the actions timed by hand in the validation UI, by type of action
    - [Import Quebec administrative boundaries (regions, MRCs, municipalities, arrondissements, etc.)](backend/src/db/quebecMunicipalities/README.md): `yarn import:quebecMunicipalities:boundaries`
    - [Import DGEQ Addresses](rust/backend/src/cli/import_dgeq_README.md)
    - [Import OSM Streets and addresses](rust/backend/src/cli/import_osm_README.md)
    - [Import RQA](rust/backend/src/cli/import_rqa_README.md): `yarn update:rqa` (downloads the latest version, replaces the table and adds the version to the history)

    **Note**: Property Assessment Roll requires separate setup. To load or replace the property registry schema (`DB_PROPERTY_REGISTRY_SCHEMA`) with a newer plain-SQL `pg_dump` (requires `psql`: in `PATH`, or its path in `PSQL_PATH` in `.env`, ex: with Postgres.app on macOS):

    ```
    export PATH=/Applications/Postgres.app/Contents/Versions/latest/bin:$PATH
    yarn replace:propertyRegistry /path/to/property_registry_quebec_YYYY_*.sql
    ```

    The dump is the source of truth: column differences are only reported as warnings. The previous schema is kept as `<schema>_old_<timestamp>` until you drop it manually. Views of other schemas reading the property registry (ex: combined `pr_addresses`) are recreated on the new schema during the swap, so dropping the previous schema with `CASCADE` does not drop them. The indexes the dump has twice under different names are dropped (`dropDuplicateIndexes.sql`). The dump carries its migrations table: run `yarn migrate:propertyRegistry` afterwards to apply the migrations it does not have. The units of the unorganized territories, grouped by MRC under a `NRxxx` code without `code_int` in the dump, then get the `code_int` of the municipality boundary containing them (`yarn assign:propertyRegistry:unorganizedTerritories`, also run alone after a new import of the boundaries).

    Then place the new units whose building was already placed in iD (see « New buildings » in [Address Validation in iD](#address-validation-in-id)), with a recent OSM import and `DB_PROPERTY_REGISTRY_IS_REFERENCE=true`:

    ```
    yarn place:newUnits --dry-run   # only prints what would be done
    yarn place:newUnits
    ```

    A unit is placed only when its lot has a single place of units, all with only the civic number and street of the RQA point, and a single OSM node within 100 m has this address. The others are listed with the reason, to place by hand in iD, and the points whose lot has no unit yet are counted.

    To read the property registry of another server instead of the local one, the other schemas staying local, set `DB_PROPERTY_REGISTRY_REMOTE_HOST`, `_PORT`, `_NAME`, `_USER`, `_PASSWORD` and `_SCHEMA` in `.env`, then (requires `psql`, see `PSQL_PATH`):

    ```
    yarn link:propertyRegistry
    ```

    It creates, next to the local schema (`DB_PROPERTY_REGISTRY_SCHEMA`, left as is), the schema `<schema>_remote` with foreign tables (`postgres_fdw`) on the remote schema, the local views and materialized views missing on the remote server (created by the local migrations) recreated on them, and a copy `<view>_remote` of each view of other schemas reading the local schema (ex: combined `pr_addresses_remote`). The data is read live, except the materialized views (ex: the street names), copied at the link like the local ones: run it again when the structure or the street names of the remote property registry change. A connection to the remote server cut without notice (ex: a change of network during a query) makes the query fail after about 25 seconds (TCP keepalives of the link, see `linkRemote.sql`) instead of leaving it waiting. Then switch with `DB_PROPERTY_REGISTRY_REMOTE=true` or `false` in `.env` and restart the api-server; the tests (`TEST_MODE`) always read the local property registry of the test database.

    `DB_PROPERTY_REGISTRY_IS_REFERENCE` tells whether the property registry read (local or remote) is the reference one, where the points of the units are corrected. In the address validation, the point of an address is moved by dragging its marker on its door:
    - `true`: the point of the unit is corrected in the property registry itself. The previous point is not kept.
    - `false` (default): nothing is written in the property registry, a copy which would then differ from the reference. The moved point is saved with the decisions, and is one of the corrections of the « SQL du rôle foncier Chaire Mobilité », to run on the reference. The remote server must be reachable (ex: through an SSH tunnel) while it is read; on macOS, the PostgreSQL server (ex: Postgres.app) needs the Local Network permission (System Settings, Privacy & Security) to reach a server of the local network. `yarn unlink:propertyRegistry` drops the remote schema and its views. The migrations and imports of the property registry always run on the local schema.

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

### Validation Web Interface

The web interface (`frontend/`, React + Vite) talks to the Rust Socket.IO server `api-server` (port `API_PORT`, default 3001). The Vite dev server proxies `/socket.io` to it. The server listens on `127.0.0.1` and refuses the requests of web pages not served from this computer (`Origin` other than `localhost` or a loopback address).

`API_ALLOWED_ORIGINS` (`.env`, empty by default) lists the origins of other pages to accept, e.g. an online iD editor with the address validation. Every page of a listed origin can write in the databases while the server runs, and send edits to OSM with the account authorized in the web interface: never add an origin shared with other people's pages.

```bash
yarn start:api  # terminal 1: Rust api-server
yarn build:dev  # terminal 2: Vite dev server, then open the URL it prints

# On other ports: --port is the port of each server, --api-port the api-server one for the Vite proxy
yarn start:api --port 3002
yarn build:dev --port 5180 --api-port 3002
```

The OSM button of the map (OpenStreetMap and road icons) downloads the OSM streets of the selected municipalities from Overpass (`OVERPASS_API_URL`) and replaces their streets, with their geometry and localized tags, in the OSM streets table. The OSM addresses are kept. The next button (OpenStreetMap and crop icons), shown when the map is zoomed in enough (0.25 square degree at most), downloads only the streets within the map bounds from the main OSM API, the one used by the editors, for when Overpass times out or refuses too many requests.

An OSM street differing from the RQRR by its name has a « Corriger le nom dans OSM… » button: it lists the corrections of its `name` or `official_name` (the discriminator goes in `official_name`), for all the OSM ways of the same name differing by the same RQRR name, then saves the checked ones in OSM in one changeset (`#ChaireMobilite fix street name`, source RQRR) and in the OSM streets table. The corrections of the spelling (accents, capital letters, hyphens) or adding a discriminator are checked; another name, e.g. a usual name instead of a route number, is to check by hand. The paths with the same `name` within 50 m of these ways (`highway` `footway`, `path` or `cycleway`: sidewalks, crossings, paths, cycleways), read from Overpass, are listed too and corrected in the same changeset. Nothing is saved when a way changed in OSM since its last download. It needs an OAuth 2 application registered in the OSM account settings (see `OSM_OAUTH_CLIENT_ID` in `.env.example`): the first time, the list gives the link of the OSM page authorizing the edits.

The address validation of a municipality has an « Ajouter les codes postaux et villes manquants dans OSM… » button: it lists the OSM addresses of the map view missing the `addr:postcode`, `addr:city`, `addr:suburb` (former municipality, in Laval) or `addr:borough` (in the municipalities with boroughs) of their combined address, and the other OSM elements with the same address (its other doors, the points of interest behind them), with the tags to add, all checked, then sends the checked ones to OSM in one changeset (`#ChaireMobilite add missing addr:postcode and addr:city`, source RQA; with `addr:suburb` or `addr:borough`, the limits of the former municipalities or of the boroughs are a source too) and saves them in the OSM addresses table. The list follows the map until it is sent: only the addresses shown on the map are sent, whatever their number, once those of a moved map are loaded, and an address unchecked by hand stays unchecked. It uses the same authorization as the street names.

Its « Ajouter les adresses manquantes de la vue dans OSM… » button adds the addresses of the map view missing from OSM, the same nodes as « Copier les adresses à ajouter dans OSM », in one changeset (`#ChaireMobilite add missing addresses`, sources RQA and Rôle d'évaluation foncière; with `addr:suburb` or `addr:borough`, the limits of the former municipalities or of the boroughs are a source too). Only those whose point was placed by hand on its door are added: the others, on a property registry or RQA point still to place, are yellow on the map and counted as left out. They are listed first, all checked, when there are fewer than 50, otherwise only counted, the list following the map as above. The area is read again in OSM before sending: an address found within 200 m with the same civic number and street is left out. The OSM elements of the area are then downloaded again.

Each selected municipality has a « Rues combinées » section. Its « Valider les rues » button saves the streets whose normalized name is in RQRR, the property registry and OSM (perfect matches) to `combined_streets`, the same rule as the CLI, except those differing between RQRR and OSM until corrected or ignored, and shows how many streets are left to validate. Once validated, the streets that can be combined after a download of the OSM streets or after a difference is ignored or reported, e.g. a difference corrected in OSM, are saved the same way without the button. The municipality gets a green check mark next to its name once no street is left to confirm, to correct or incomplete, and only after a whole validation confirmed it: the validation starts by itself when nothing is left, and is not run again when the municipality is opened later without a change. A « Prochaine rue à corriger » button above goes from south to north through the RQRR road segments and OSM streets differing from the other source, then through the streets not combined or combined with an error; once a street is decided, it carries on from there, by itself when « Passer à la suivante après une décision » is checked. A street whose OSM streets miss the discriminator of the RQRR (`official_name` to add in OSM) is a single stop, given once. Four lists follow, each street with its sources: the confirmed combined streets (green check mark, no RQRR / OSM difference), the streets in RQRR, PR and OSM but to check first (RQRR segments in parts more than 100 m apart, or ambiguous discriminator), with a « Confirmer » button, the streets in RQRR, PR and OSM but differing between RQRR and OSM (geometry or discriminator), the streets not in all of RQRR, PR and OSM (after a validation) and the ignored streets. A click selects the RQRR street and fits the map to its segments.

The selected street shows its RQA address points (dark purple) and the points of its property registry units (pink). The left panel gives the number of addresses of its combined street in DGEQ, PR (units), RQA and ODA, or « ? » when the combined street has no name in the source (not matched yet, so the count is unknown rather than 0).

### Address Validation in iD

The [iD fork of the maintainer](https://github.com/kaligrafy/iD) shows the property registry units, the lots of the [cadastre](#quebec-cadastre-optional) and the RQA points over the OSM data, to put the point of each unit on its door. It talks to the same `api-server` as the web interface:

1. Start the server: `yarn start:api`. Restart it after each update. The points can only be saved when `DB_PROPERTY_REGISTRY_IS_REFERENCE=true` (see above).
2. When iD is not served from this computer, add its exact origin to `API_ALLOWED_ORIGINS` (see above), then restart the server.
3. In iD, « Map data » pane, « Property registry points » section, enter the address of the server, e.g. `http://127.0.0.1:3001`. Only an address of this computer is accepted. iD remembers it and connects by itself. Once connected, another address, or an empty one to turn the validation off, is used after the page is reloaded. The browser can ask to allow the page to reach the local network.

The units are loaded with the map, at the zoom levels where iD shows the OSM data. An address of OSM is a pale white ring instead of the marker of iD, and the units to align a ring around it, with the color of their number of flats. The middle stays visible, to see the door: 2 m around it, but at least 2 pixels. Once aligned, the units are only a small dot of this color, shown from zoom 17 without the ring of their OSM address, and half transparent with its texts once it is saved. A dashed red ring goes around the aligned units whose address is not in OSM: at least one number of each of their addresses is missing there. A dotted orange ring goes around the OSM doors whose address has no city, postal code, suburb or borough while the RQA gives it: all its addresses with this number and street within 150 m have the same value. A tag with another value in OSM is not missing. The ring is there without `addr:postcode` even when the RQA has no postal code, or several, until it is typed or decided that the address has none (see « No postal code » below). « Complete the address », in the right click menu of the address, adds these tags, and the « Complete the addresses » button does it for all the ones of the view, in one step to undo: they are OSM edits, to save with the changeset. From zoom 18, the texts beside give the addresses. A point being dragged is only a red dot, under the center of a cursor open in the middle: its rings and all the texts are hidden until it is dropped. The cursor is the same as soon as Shift is pressed in a lot whose units can be placed. Then:

| Gesture               | Effect                                                                                                                                                                                                                                                                                                                                       |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Shift                 | Hides the texts of the map as long as it is down with the mouse over the map, to see the doors they cover                                                                                                                                                                                                                                    |
| Shift+click           | Puts the units of the clicked lot there with their OSM door, when they are all at the same place. On an OSM door, or when their own door is on a building outline, the units go to the door instead. Without cadastre, it selects as in iD. With units selected, only in their lot: elsewhere, see the selection of several addresses below. |
| Drag a point          | Moves the property registry point, its RQA point and its OSM door together, whichever of the three is dragged, with the snapping of iD. A door on a building outline is only moved by dragging the door itself: otherwise the two others go back to it.                                                                                      |
| `M` on an OSM door    | The « Move » operation of iD: its property registry and RQA points follow                                                                                                                                                                                                                                                                    |
| Alt+drag              | Same as without Alt, without snapping, as in iD                                                                                                                                                                                                                                                                                              |
| Right click on a door | « Separate from the registry »: they no longer follow each other. Units dropped on a door are linked again.                                                                                                                                                                                                                                  |
| Right click, address  | « Accept the other lot » when it is to check, also on its unit: as the button of its panel. « Complete the address » with a dotted orange ring: adds the tags given by the RQA. « Create the OSM address », « Separate … » and « Group … »: as the buttons of its panel. No street-level imagery in this menu.                               |
| Right click, entrance | « Convert to entrance=… »: `home`, `main`, `shop` or `yes`. Only changes this tag of the OSM door. On aligned units with a single address missing in OSM, creates it with this tag.                                                                                                                                                          |
| Click on a point      | Selects its OSM door, saved or not, instead of the units or of the RQA point. Units without door have their own panel, with their warnings and the number of the lot.                                                                                                                                                                        |
| `+`                   | Saves the points, then goes to the next unit to align, from south to north, in the borough or former municipality of the map, otherwise in its municipality; once all are aligned, to the next address to check                                                                                                                              |
| Ctrl+Z / ⌘Z           | Undoes a move, with the OSM edits, in their order                                                                                                                                                                                                                                                                                            |
| Ctrl+Shift+S / ⌘⇧S    | Saves the points in the property registry only, nothing is sent to OSM                                                                                                                                                                                                                                                                       |

A door is an OSM entrance, or a node with only an address: not a shop with an address, nor the end of an address interpolation line. It is linked to units at the same point, or, when their lot has a single door with an address and a single place of units, to those with its civic number; a line joins them until they are at the same point. Shift+click on the door where the units already are moves them with it to the exact click. The RQA point of a house follows its units when it is the only one of the lot, with the same civic number. A lot without units nor another number, of 100 m at most, which touches the lot of a single house with exactly the same owners, is a part of the lot of this house. The moved doors are OSM edits: they are saved with the changeset, not with the points.

Under the panel of iD, an OSM address or entrance has a section for each source with this address, collapsed until opened: its units with the number of the lot, to compare with the one declared by the RQA, then the columns of the RQA and of the DGEQ. The warnings of its units are always open. The values shared by the units of a building are written once.

When Shift+click puts units somewhere else in their lot, or a drag anywhere, and OSM has none of their addresses, the ones of the RQA are added to OSM there, in the same step, as another OSM edit to save with the changeset: on new nodes, the first one being instead the entrance where the units are put, if any. They are the addresses of the numbers of the units, or of their range, then the other ones of the lot on the same street, except the ones of the units of another place and of vacant lots. By default:

- The units of a number share one node, and are not written in OSM.
- Each civic number and each suffix has its own node, beside the first one: 1.1 m apart, in the lot, as units up to 1 m apart are at the same place. The units of a number go to its node.

A house can be on two lots, or its unit in a lot across the street from its door: drag the unit to the door. The lot of the door keeps its own units: Shift+click there only places them. The panel then gives the « Original lot » of the unit, which `moved_points` keeps with its RQA point. It is not known for a unit without RQA point.

Nothing is added when OSM has an address in the lot of the units that neither the property registry nor the RQA has there. The street of the addresses must be combined, their postal code known and unique, and their city not to choose: otherwise a message tells that they are not added.

The « Add the addresses » button of the bar does the same for all the units of the map view which are already on their door, e.g. aligned before iD added their address: the addresses missing in OSM are added in one step to undo, only moving the units whose number is on a node beside. An address that two places of the view have is left out. The message gives how many aligned points are still without address.

The panel of aligned units and the one of an OSM address have buttons to choose otherwise, before or after. They only change the OSM edits and the points of the registry, in one step to undo, and name what differs: the suffixes, the units, the civic numbers, or the addresses when several of them do.

- « Create the OSM address »: the only missing one, on one node.
- « Separate … into distinct address nodes »: the selected node keeps its place, its other tags and its first number. Its other numbers, and the addresses of the lot which are missing in OSM, have their own node beside. For an address with 2 to 10 units in the RQA, one node for each, with the same tags. It is not proposed when OSM already has this address on several nodes, e.g. for the units of separate buildings.
- « Group … into a single address node »: the nodes of the lot close to the address, each one within 1.5 m of another one, with the missing addresses when their units are there too, or the nodes selected one by one, whatever their distance. The node with their numbers, e.g. `12;12A`, is at their center, or on the entrance or the building corner that one of them is. The oldest node is kept, with the other tags of all of them. An entrance left aside only loses its address. The street, the city and the postal code must be the same: when only the postal codes differ, the panel tells it.

An address node dropped on another one also joins it, as any node in iD, unless Alt is pressed.

Several addresses can be selected together, units and OSM elements: with the lasso of iD (Shift+drag), or with Shift+click, which adds what is clicked to the selection or removes it from it. In the lot of the only selected place, Shift+click still puts the units there; with several places selected, it never moves anything. With nothing selected, it puts the units of the clicked lot there: the first address is selected by a click. A right click on one of the selected addresses then has, for all of them, in one step to undo:

- « Create the OSM addresses »: the missing address of each place. A place with several missing addresses, or with the one of another selected place, is left: a message gives their number.
- « Group the selected addresses »: one node for each group of addresses close to each other. The groups with different postal codes are left, and counted in a message. It is also a button of the panel, and an action whose shortcut is set in the « Keyboard Shortcuts » section, without any at first.

New buildings: a RQA point which no unit follows, as the property registry does not have the building yet, is selected by a click and dragged to its door by itself. Its address is added to OSM there in the same step, on the door under the mouse or on a new node, unless OSM already has it within 150 m. A door with another address keeps it: a message tells that nothing is added. The point is saved in `moved_points` without unit. Once the property registry has the unit, `yarn place:newUnits` (see the CLI tools) puts it on the OSM node with the RQA point.

An address which is in the property registry but not in the RQA is added by hand: with its units on their door and no other address in their lot, their panel, or the one of the entrance where they are, has an « Add to OSM » button with the postal code to type. The field first has the one of the DGEQ, when it has a single one for this address. The city, the suburb and the borough are the ones its RQA neighbours share on this street, within 150 m.

The RQA addresses whose building was destroyed, unless the RQA still has them elsewhere, are a red cross with their date from zoom 18, and are named in the panel of the units of their lot. The RQA only gives the ones of the year before its publication: an older one is simply missing.

« Show the former RQA addresses », in the address validation section of the map data, hidden by default, adds what the history of the RQA has (see `yarn update:rqa`):

- The addresses which are no longer in the RQA at all, neither current nor destroyed: a grey cross at their last known point, with the first version, `…` when they can be older than the history, and the last one with them. They are also named in the panel of their lot. The RQA does not tell why it removed most of them: the building can still be there. The few ones with an end date are shown as destroyed.
- What changed in the RQA addresses of the door from a version to another, in their RQA section: the last changes first, e.g. a point moved, or another postal code.

The « Actions and notes » section of the panel of an address is where its decisions are taken, with a menu, a text and a list of the saved ones, each with a button to undo it. They are the ones of the web interface (table `combined_address_decisions`), for all the units and RQA addresses at this door:

| Action                       | Effect                                                                                                                                                                                                                                                                                                                                                                                                 |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Note                         | Keeps the text, without any other effect. The web interface does not show it.                                                                                                                                                                                                                                                                                                                          |
| Postpone                     | See below. The text is the reason.                                                                                                                                                                                                                                                                                                                                                                     |
| Building probably demolished | Postpones the address with this reason, followed by the text                                                                                                                                                                                                                                                                                                                                           |
| Ignore                       | The address is ignored in every source, as with « Ignore » in the web interface, with the text as reason, and iD removes it from OSM, in one step to undo: a node with nothing else is deleted, an entrance, a building or a shop only loses its address. Its units are no longer to align nor to add to OSM. In the web interface, it is to validate again until the OSM data without it is imported. |
| Report to the RQA            | Exported with the RQA reports of the web interface, with the text: the RQA addresses (`adresse_signalee`), or else the address the RQA does not have (`adresse_manquante`, « Keep and combine »), then no longer postponed                                                                                                                                                                             |
| Report to the MAMH           | Exported with the MAMH reports of the web interface, with the text: the property registry addresses, or else the RQA addresses that the property registry does not have                                                                                                                                                                                                                                |
| No postal code               | The RQA addresses have no postal code of Canada Post, e.g. a station, whatever the RQA has: `addr:postcode` is neither added nor missing in OSM, here and in the web interface. The text is the reason, which is optional.                                                                                                                                                                             |

The reasons and the notes are always in French, whatever the language of iD or of the web interface, as they are sent to the MRNF, the MTMD and the MAMH. The ones written by iD are in French, the ones which are typed are saved as they are.

A postponed address cannot be settled yet. The units are postponed once their moves are saved. iD removes their addresses from OSM, as for the ignored ones. They have no dashed red ring, are not added to OSM, no longer count in the units to align, and their texts give the reason. Once the property registry changes one of these units (its point, use, building value, flats or addresses), it is to validate again, in orange. This includes a point moved afterwards in iD. It is also to validate again a year after it was postponed, even without any change; postponing it again starts a new year. A postponed address which is still in OSM, e.g. added there since, has a solid purple ring around its OSM element, and a button to remove it in its panel. « Next address » goes to the ones of the sector. An address that another unit has too, neither postponed nor ignored, stays in OSM. A RQA address without property registry unit is postponed and removed the same way, until the RQA changes it or for a year.

The changesets of iD adding or correcting addresses have their sources: `RQA;MRNF` when the RQA has one of these addresses or gave their missing tags, `MAMH;Rôle d'évaluation foncière` when the property registry has one. They can be changed in the panel to save.

Each address, on the map and in the side panel, has the corrected name of its combined street, then its sources: `12 Rue Bach · OSM PR RQA DGEQ` (PR: property registry). A source is there when it has the civic number on this street, both ends for a range. OSM is as edited in iD, within 150 m, without the address interpolation lines. An address without sources is on a street which is not combined: it keeps the name of its source. An OSM address different from the one of the units or RQA points at its place is written too, with `OSM` only. The RQA points which are not on a ring are small dots, except the only one of a lot whose unit already has its address with `RQA` in its texts: it is hidden.

An address of the RQA or of OSM in a lot where no unit has its number, while a unit within 100 m has it on the same street, is to check, unless the two lots touch with exactly the same owners and only the one of the unit has a civic number: it is highlighted in blue on the map, and an orange dotted line goes to this unit. The warning goes away once corrected, or with the « Checked, keep as is » button in the panel of the unit, until its source changes (table `combined_checked_warnings`). A sector is done only when its units are aligned and its warnings are settled.

The bar over the map gives the active sector, how many units are left to align and addresses to check there (a click goes to the next one), and the points to save. Its « Next address » button goes to the next address to process of the sector, whatever is left to do there, from south to north: its units to align, its warnings, the addresses missing in OSM and not reported, the ones without some tags in OSM, the postponed ones still in OSM, the ones too far or several times there, and the ones to validate, e.g. with a suffix or a range which the sources do not share. An address to validate is passed over once it is in OSM with its tags, even when the web interface still has it to validate; one too far or several times in OSM, once it is there only on its door. It has no shortcut at first: it is set as the one of a preset, in the « Keyboard Shortcuts » section. The first click in a sector asks the API for the last five kinds: it matches all the addresses of the sector, which takes from seconds to more than a minute. The button does not wait for them: meanwhile, it uses the last list made for the sector (table `combined_addresses_to_process`), or only goes to the units to align and to the warnings when there is none. The active sector follows the map, unless the « Freeze » checkbox keeps it, e.g. along its limits: the button then stays in it wherever the map goes, until the checkbox is cleared or the page is loaded again. Another sector of the municipality can be chosen in it. With OSM elements selected other than the door of units, Shift+click and `+` typed with Shift keep their effect in iD; `+` of the numeric pad does not. A moved unit is marked as aligned on its door (`geog_changed_entrance_aligned`). The moves are kept in the browser until they are saved: with the shortcut, the button of the bar, `+`, or after the OSM edits are saved. When a save fails, they stay to be saved. When the page is loaded again, they are put back in one step, which can be undone, or after the choice made in iD to restore or discard the OSM edits. As for these edits, only one tab at a time keeps them. Neither the units, the lots nor the owners are ever sent to OSM.

Two tables are saved with the points, in the same transaction: `moved_points` (RQA schema) has the new points of the RQA addresses, each with the unit, the lot and the OSM node it was placed with, and `combined_separated_units` the units which do not follow their OSM door. The unit and the lot are empty for a RQA point placed without unit, see « New buildings ». The RQA itself stays as imported, and the combination of the addresses does not read these new points.

When the door of a unit cannot be seen, « Approximate point » in the menu of the actions of its panel marks its point as approximate (`geog_approximate`), with the largest distance to the right place, in metres (`geog_approximate_max_error_distance_m`). The distance to the farthest corner of its lot is proposed, with a yellow line whose end can be dragged, even out of the lot, until the distance is confirmed. The point is then done, with a halo of pink dots on the map. The address of this point in OSM has the distance in its `accuracy:meters` tag: both change together, and without this tag the point is exact again. Units put on another OSM address are as approximate as it is. The combined address keeps the approximation (`geog_approximate`, `geog_approximate_max_error_distance_m`) as long as its point is the one of this unit. An OSM address without unit, e.g. a station, has the same choice: its distance is then only in this tag.

The addresses are still combined in the web interface, which also has the other decisions.

### CLI Tools Reference

| Tool                        | Purpose                                                       | Example Usage                                                        |
| --------------------------- | ------------------------------------------------------------- | -------------------------------------------------------------------- |
| `parse-street`              | Parse individual street names into components                 | `cargo run --bin parse-street -- --street "Rue de la Montagne Nord"` |
| `import-quebec-odonyms`     | Import official street names                                  | `cargo run --bin import-quebec-odonyms`                              |
| `import-statcan-oda`        | Import Statistics Canada addresses                            | `cargo run --bin import-statcan-oda`                                 |
| `import-dgeq`               | Import electoral addresses                                    | `cargo run --bin import-dgeq`                                        |
| `import-osm`                | Import OpenStreetMap data                                     | `cargo run --bin import-osm`                                         |
| `update-rqa`                | Add RQA versions to the history, replace the RQA addresses    | `yarn update:rqa`                                                    |
| `place-new-units`           | Place the new units on the address added before them in iD    | `yarn place:newUnits --dry-run`                                      |
| `report-qo-renamed-streets` | CSV of combined streets with a desofficialized name (renamed) | `cargo run --bin report-qo-renamed-streets > renamed.csv`            |

All CLI tools are located in `rust/backend/src/cli/` with corresponding README files for detailed documentation.

### Database Migrations

The project uses a TypeScript-based migration system:

```bash
# Run all migrations
yarn migrate

# Rollback the last migrations of one source (here the combined schema)
yarn migrate:combined:rollback
```

To run tests, you also must run

```bash
# Run all migrations
yarn migrate:test
```

**Migration Files Location**: `backend/src/db/*/migrations/`

- Each data source has its own schema and migration directory
- Migrations are numbered sequentially (YYYY_NNN_description.ts)
- The combined tables keep the identifiers of the source rows without foreign keys: the source tables are replaced at each import

### Database Backup

```bash
yarn backup:db [output directory]                # the next three parts, one after the other
yarn backup:propertyRegistry [output directory]  # after moving points of the property registry
yarn backup:rqa [output directory]               # after `yarn update:rqa`
yarn backup:others [output directory]            # all the other schemas, ex: the validated streets
yarn backup:cadastre [output directory]          # after loading a new version of the cadastre
```

The output directory, which must exist, is `DB_BACKUP_DIR` of `.env` by default, or `backups/` when it is empty. It can be a synchronized folder (ex: of a cloud storage): each zip is moved to it only once complete.

[`backupDatabase.sh`](backend/src/db/backupDatabase.sh) writes `<DB_NAME>_<part>_<date>.zip` for each part, holding one plain SQL `pg_dump` file: the schemas, with their tables, data, migrations tables and the extensions they use, without owner nor privileges. The tables of the DGEQ and of the ODA and the road segments of the RQRR are dumped without their data. The part is `DB_PROPERTY_REGISTRY_SCHEMA`, `DB_RQA_SCHEMA`, `others` or `cadastre` (the schemas named `cadastre*`). The previous copies of the property registry (`<schema>_old_*`), the remote one (`postgres_fdw`) and the view reading it are in none of them. The file of the [cadastre](#quebec-cadastre-optional) names the owners of the lots: keep it private.

To restore them in a new database:

1. Run the SQL files in this order, as the views of the other schemas read the first two: `unzip -p <backup>.zip | psql -d <database> -v ON_ERROR_STOP=1` for the property registry, the RQA, then the others. The one of the cadastre can be run at any time.
2. Import the DGEQ and ODA addresses (see step 7 of the installation) and the RQRR (`yarn import:rqrr`) again.
3. With `DB_PROPERTY_REGISTRY_REMOTE=true`: `yarn link:propertyRegistry`.

### Typical Workflow

1. **Import Base Data**: Start with municipalities and official street names
2. **Import Address Sources**: Load data from Property Registry, DGEQ, OSM, etc.
3. **Run Validation**: Use the street validator CLI to resolve conflicts
4. **Quality Assurance**: Review ignored streets, errors, and missing discriminators
5. **Export Results**: Generate standardized address databases

The validation process creates a comprehensive audit trail of all decisions, enabling reproducible address standardization across Quebec municipalities.

## License

MIT License: see [LICENSE](LICENSE).
