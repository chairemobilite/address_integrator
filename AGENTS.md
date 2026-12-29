# Guide for AI agents

How the repo is organized and where the shared code lives. The project overview, terminology and
rules are in [`.cursor/rules/project-rule.mdc`](.cursor/rules/project-rule.mdc); the methodologies in
[`Methodology-Addresses.md`](Methodology-Addresses.md) and [`Methodology-StreetNames.md`](Methodology-StreetNames.md).

## Layout

| Path                              | Role                                                                                   |
| --------------------------------- | -------------------------------------------------------------------------------------- |
| `rust/shared/src`                 | Types, street parsing settings (`config/`), postal and address formatters (`utils.rs`) |
| `rust/backend/src/api`            | Socket.IO handlers of the web UI (`router()` in `api/mod.rs`), one file per namespace  |
| `rust/backend/src/db`             | sqlx queries, one folder per source; `combined/` holds the cross-source logic          |
| `rust/backend/src/cli`, `src/bin` | Import tools, street validation of the UI, `parse-street`, `api-server`                |
| `rust/backend/src/utils`          | `parse_street`, municipality codes                                                     |
| `rust/backend/src/mappers`        | CSV and DB conversions (Quebec odonyms, ODA)                                           |
| `rust/backend/tests`              | Integration tests (database)                                                           |
| `backend/src/db/<source>`         | Knex migrations (`migrations/YYYY_NNN_*.ts`), `knexfile.ts`, setup and import scripts  |
| `frontend/src`                    | React + MapLibre validation UI (`App.tsx`), `components/`, `config/`, `map/`           |

Sources folders: `combined`, `dgeq`, `openStreetMap`, `propertyRegistry`, `quebecMunicipalities`,
`quebecOdonyms`, `quebecToponyms`, `rqa`, `rqrr`, `statCanOda`.

## Running

- `yarn migrate`: all schemas, in dependency order (root `package.json`)
- `yarn start:api`: UI backend (127.0.0.1, port `API_PORT`), `yarn build:dev`: UI (Vite dev server)
- `yarn test:rust`: Rust unit tests, `yarn test:frontend`: UI tests, `yarn lint:rust`: clippy
- Restart `api-server` after any Rust change: the UI keeps calling the old binary otherwise

## Shared code (reuse before writing)

| Need                                                                        | Where                                                                                                     |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Generics, determinants (particules), orientations, number suffixes, accents | `rust/shared/src/config/` (`normalize_latin_text`, `unabbreviate_saint`, `standardize_orientation`)       |
| Parse, correct, normalize a street name                                     | `rust/backend/src/utils/street_names.rs` (`parse_street`, `correct_street_name`, `normalize_street_name`) |
| Database pool                                                               | `db::get_shared_pool` (`rust/backend/src/db/mod.rs`), honours `TEST_MODE`                                 |
| Schema and table names from the environment, schema-qualified names         | `rust/backend/src/db/env_names.rs` (`env_names!`, `qualified_table`)                                      |
| Cadastre lots and their owners (licensed, never published)                  | `rust/backend/src/db/cadastre/lots.rs` (`lots_in_bounds`)                                                 |
| Municipality codes                                                          | `rust/backend/src/utils/municipality.rs`                                                                  |
| Postal code, full address text                                              | `rust/shared/src/utils.rs`                                                                                |
| Versions of the RQA and history of its addresses                            | `rust/backend/src/db/rqa/address_versions.rs`, `address_history.rs`, `rust/backend/src/cli/update_rqa.rs` |
| RQA corrected units and suffixes                                            | `rust/backend/src/db/rqa/corrected_units.rs`                                                              |
| Combined addresses on the map, PR units and ranges                          | `rust/backend/src/db/combined/matched_addresses/`, `missing_rqa_units.rs`                                 |
| OSM tags of a combined address (`etiquettes_osm`)                           | `rust/backend/src/db/combined/matched_addresses/osm_tags.rs`                                              |
| Address decisions (ignore, postpone, report)                                | `rust/backend/src/db/combined/address_decisions.rs`, `decision_versions.rs`, UI `AddressDecisionMenu.tsx` |
| Units and RQA points in iD: tile, addresses, sector, points, warnings       | `rust/backend/src/db/combined/registry_alignment/`                                                        |
| Report of a municipality (counts and lists of its streets and addresses)    | `rust/backend/src/db/combined/municipality_report/`, UI `MunicipalityReport.tsx`, `reportMarkdown.ts`     |
| Ignored addresses, source fingerprints to validate them again               | `rust/backend/src/db/combined/matched_addresses/ignored.rs`                                               |
| OSM address interpolation lines (import, state, lines to delete)            | `rust/backend/src/db/openstreetmap/interpolations_import.rs`, `db/combined/interpolation_lines.rs`        |
| OSM tags of a street and their columns in the streets table                 | `rust/backend/src/db/openstreetmap/streets_import.rs` (`STREET_TAGS`)                                     |
| OSM edits from the UI (changeset, OAuth, street name fixes)                 | `rust/backend/src/db/openstreetmap/name_fixes.rs`, `osm_changeset.rs`, `osm_authorization.rs`             |
| Missing postal codes, cities, suburbs, boroughs added to OSM from the UI    | `rust/backend/src/db/openstreetmap/address_tags.rs`, UI `OsmMissingAddressTags.tsx`                       |
| Missing addresses added to OSM as nodes from the UI                         | `rust/backend/src/db/openstreetmap/address_nodes.rs`, `nodes_on_door.rs`, UI `OsmMissingAddresses.tsx`    |
| Confirmation of the edits sent to OSM (checkboxes, authorization)           | UI `OsmEditConfirmation.tsx`                                                                              |
| Socket.IO request from the UI                                               | `frontend/src/socket.ts` (`request`, ack `{status, result}`)                                              |
| Source row text (civic, units, postal codes)                                | `frontend/src/components/sourceRowSummary.ts`                                                             |
| Toggle button on the map                                                    | `frontend/src/components/MapToggleControl.tsx`                                                            |
| Base maps, glyphs                                                           | `frontend/src/config/baseMapLayers.ts`                                                                    |
| Map view in the URL                                                         | `frontend/src/map/urlView.ts`                                                                             |
| Knex configuration of the migrations of a source (`knexfile.ts`)            | `backend/src/db/knexConfig.ts` (`knexConfig`)                                                             |
| Knex timestamp trigger                                                      | `backend/src/db/utils/onUpdateTimestampFunction.ts`, `backend/src/db/functions.ts`                        |
| Unit tests changing or reading environment variables                        | `rust/backend/src/test_env.rs` (`lock_env`), `rust/shared/src/config/mod.rs` tests (`lock_env`)           |

## Conventions

- Code says _street_; _odonym_ only for sources using the term (Quebec odonyms, RQRR `odonyme_*`)
- Rust unit tests at the end of their file, parametric (`cases` arrays or `test.each`)
- Bilingual docs: `NAME.md` and `NAME.fr.md`, changed in the same commit
- Never commit `renamed.csv`; never push or force-push (the developer does it)
- SQL filters on a large array: `col IN (SELECT unnest($1::int[]))`, not `col = ANY($1)`, which reads
  the whole array for each row once the prepared statement has a generic plan; except on the remote property
  registry (postgres_fdw), where `= ANY` is sent to the remote server and `unnest` is read row by row

## Cleanup candidates

[`AUDIT_TODO.md`](AUDIT_TODO.md) sections 1 to 4 list the open cleanups (dead code, duplicates, indexes,
slow queries, long functions). [`STATS_2026.md`](STATS_2026.md) keeps the measures without a task, e.g. the
study of the RQA matricule to property registry link. `cargo clippy --workspace --all-targets --all-features` has no
warning: keep it that way.
