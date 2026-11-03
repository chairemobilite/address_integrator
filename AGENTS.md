# Guide for AI agents

How the repo is organized and where the shared code lives. The project overview, terminology and
rules are in [`.cursor/rules/project-rule.mdc`](.cursor/rules/project-rule.mdc); the methodologies in
[`Methodology-Addresses.md`](Methodology-Addresses.md) and [`Methodology-StreetNames.md`](Methodology-StreetNames.md).

## Layout

| Path                              | Role                                                                                   |
| --------------------------------- | -------------------------------------------------------------------------------------- |
| `rust/shared/src`                 | Types, street parsing config (`config.rs`), postal and address formatters (`utils.rs`) |
| `rust/backend/src/api`            | Socket.IO handlers of the web UI (`router()` in `api/mod.rs`), one file per namespace  |
| `rust/backend/src/db`             | sqlx queries, one folder per source; `combined/` holds the cross-source logic          |
| `rust/backend/src/cli`, `src/bin` | Import tools, street and address validators, `parse-street`, `api-server`              |
| `rust/backend/src/utils`          | `parse_street`, municipality codes, Canada Post client, property registry matcher      |
| `rust/backend/src/mappers`        | CSV and DB conversions (Quebec odonyms, ODA, property registry)                        |
| `rust/backend/tests`              | Integration tests (database)                                                           |
| `backend/src/db/<source>`         | Knex migrations (`migrations/YYYY_NNN_*.ts`), `knexfile.ts`, setup and import scripts  |
| `frontend/src`                    | React + MapLibre validation UI (`App.tsx`), `components/`, `config/`, `map/`           |
| `legacy/`                         | Old JS pipeline, not used                                                              |

Sources folders: `combined`, `dgeq`, `openStreetMap`, `propertyRegistry`, `quebecMunicipalities`,
`quebecOdonyms`, `quebecToponyms`, `rqa`, `rqrr`, `statCanOda`.

## Running

- `yarn migrate`: all schemas, in dependency order (root `package.json`)
- `cd rust && API_PORT=3001 cargo run --bin api-server`: UI backend (127.0.0.1)
- `cd rust && cargo test -p backend --lib`: unit tests; `yarn test` in `frontend/` for the UI
- Restart `api-server` after any Rust change: the UI keeps calling the old binary otherwise

## Shared code (reuse before writing)

| Need                                                                        | Where                                                                                                     |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| Generics, determinants (particules), orientations, number suffixes, accents | `rust/shared/src/config.rs` (`normalize_latin_text`, `unabbreviate_saint`, `standardize_orientation`)     |
| Parse, correct, normalize a street name                                     | `rust/backend/src/utils/street_names.rs` (`parse_street`, `correct_street_name`, `normalize_street_name`) |
| Database pool                                                               | `db::get_shared_pool` (`rust/backend/src/db/mod.rs`), honours `TEST_MODE`                                 |
| Municipality codes                                                          | `rust/backend/src/utils/municipality.rs`                                                                  |
| Postal code, full address text                                              | `rust/shared/src/utils.rs`                                                                                |
| RQA corrected units and suffixes                                            | `rust/backend/src/db/rqa/corrected_units.rs`                                                              |
| Combined addresses on the map, PR units and ranges                          | `rust/backend/src/db/combined/matched_addresses.rs`, `missing_rqa_units.rs`                               |
| Address decisions (ignore, postpone, report)                                | `rust/backend/src/db/combined/address_decisions.rs`, UI `AddressDecisionMenu.tsx`                         |
| Socket.IO request from the UI                                               | `frontend/src/socket.ts` (`request`, ack `{status, result}`)                                              |
| Source row text (civic, units, postal codes)                                | `frontend/src/components/sourceRowSummary.ts`                                                             |
| Base maps, glyphs                                                           | `frontend/src/config/baseMapLayers.ts`                                                                    |
| Map view in the URL                                                         | `frontend/src/map/urlView.ts`                                                                             |
| Knex timestamp trigger                                                      | `backend/src/db/utils/onUpdateTimestampFunction.ts`, `backend/src/db/functions.ts`                        |

## Conventions

- Code says _street_; _odonym_ only for sources using the term (Quebec odonyms, RQRR `odonyme_*`)
- Rust unit tests at the end of their file, parametric (`cases` arrays or `test.each`)
- Bilingual docs: `NAME.md` and `NAME.fr.md`, changed in the same commit
- Never commit `renamed.csv`; never push or force-push (the developer does it)

## Cleanup candidates (reviewed Nov 2026)

Ranked by value. To validate with the developer before changing.

1. RQA/DGEQ count header copied in `cli/street_validation/models.rs` (`display_street_info`) and
   `streets_iteration.rs`.
2. Postal code formatting differs between Rust `format_postal_code_with_space` (uppercase, 6 characters
   only) and the UI `formatPostalCode`.
3. `AUDIT_TODO.md` is stale (mentions `Methodology.md`, Adresses Québec, removed files).
4. `rust/backend/tests/street_validation_tests.rs` does not compile (`process_perfect_matches` takes
   6 arguments).
