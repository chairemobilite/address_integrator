# RQA Import Tool

Import the [Référentiel québécois des adresses](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-des-adresses) (RQA) from the official GPKG into PostGIS.

The RQA is an address-centric flat file (one point per address, odonym components already split). This CLI uses `ogr2ogr` to load the GPKG, then copies rows into the Knex-managed `addresses` table as `geography(Point, 4326)`.

## Prerequisites

- GDAL (`ogrinfo`, `ogr2ogr`) on `PATH`
- `unzip` on `PATH` if you pass a `.zip`
- Schema created with `yarn migrate:rqa` (or `yarn migrate`)
- `.env` variables `DB_RQA_SCHEMA` and `DB_RQA_TABLE_ADDRESSES`

## Usage

```bash
# From rust/backend, after yarn migrate:rqa
cargo run --bin import-rqa -- --file /path/to/RQA.gpkg --truncate --yes

# Zip containing a single RQA.gpkg
cargo run --bin import-rqa -- --file /path/to/RQA_GPKG.zip --truncate --yes

# Inspect the GPKG without writing
cargo run --bin import-rqa -- --file /path/to/RQA.gpkg --dry-run
```

## Options

- `-f, --file <path>`: `.gpkg` or `.zip` containing one `.gpkg` (required)
- `--layer <name>`: GPKG layer (default: `RQA`)
- `-d, --truncate`: empty the table before insert (recommended for a full monthly snapshot)
- `-y, --yes`: confirm truncate without a prompt (required in non-interactive mode)
- `--dry-run`: validate the file and the table, write nothing
- `--skip-db`: only inspect the GPKG

Without `--truncate`, rows are upserted on `identifiant_unique_adresse`.

## After import

The materialized view `rqa_street_names_by_municipality_code` is refreshed automatically. The street validation reads street names from that view.
