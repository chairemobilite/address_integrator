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

## Updates and history: `update-rqa`

The RQA is published again each month, replacing the previous file. `yarn update:rqa`, from the root of the repository:

1. compares the date of the published GPKG with the files already added, and stops when it is not a new one;
2. downloads it in `backups/rqa/<date of publication>/`, where it is kept: a file already there is not downloaded again;
3. loads it in a staging table and checks it: expected columns, one version, no abnormal drop in the number of addresses, no municipality of 10 addresses or more with all of them missing (those of a municipality merged with another one keep their identifier). A file which seems incomplete is refused, unless `--force` is given;
4. adds the version to the history of the addresses;
5. replaces the addresses table, when the version is later than the one it has;
6. deletes the saved street validation of the municipalities whose RQA street names changed: their streets are to validate again, their combined streets and the decisions taken on them being kept.

Steps 4 to 6 are one transaction: after an error, the addresses and their history are as before. The validation interface waits for the addresses during step 5, for a few minutes: do not use it meanwhile.

```bash
# Published file, when it is a new one
yarn update:rqa

# Files of former versions, from the oldest one to the latest one: .gpkg, .csv, or .zip containing one
yarn update:rqa --file /path/to/2026-10/RQA_CSV.zip /path/to/2026-12/RQA_CSV.zip
```

`yarn start:api` also compares the published file with the history, and tells in its log when there is a new version to add. It downloads nothing.

A CSV file only fills the history: those of the first versions do not have all the columns of the addresses table. The versions are added from the oldest one to the latest one: a version older than the latest one of the history is refused, and a version it already has is skipped. Without the version of a month, what changed in this month is in the changes of the next version added.

### Tables of the history

| Table              | Rows                                                                                                                                 |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------ |
| `address_versions` | One per version added, with its file and number of addresses                                                                         |
| `address_history`  | One per address ever seen, with its first version, the last one (null while the address is in the latest version) and its last state |
| `address_changes`  | One per change of an address in a version, with the former and new values                                                            |

The kinds of changes are `absent` (from this version), `returned` (after an absence), `end_date`, `civic_number`, `unit`, `street`, `postal_code`, `municipality`, `lot`, and `point` when it moved more than 10 m.

The end of an address in the RQA is not the date of a demolition. The RQA gives an end date (`date_fin`) to some of the addresses it removes, the day of their removal from its data, and other addresses disappear from a version to the next one without any. A removed address can also be replaced by another one with the same civic number.
