# Audit complet du repo — juillet 2026

Mise à jour novembre 2026 : points vérifiés contre le code ; les points faits ou obsolètes sont retirés.

Audit réalisé sur l'ensemble du repo (`rust/`, `backend/`, `frontend/`, migrations, docs) suite à
la décision de retirer **Adresses Québec (AQ / GéoBâti)** au profit du nouveau
**[Référentiel québécois des adresses (RQA)](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-des-adresses)**
(MRNF, mise à jour mensuelle, CSV/GPKG, licence CC-BY 4.0, service web prévu été 2026).

Méthode: `cargo check` + `cargo clippy --workspace --all-targets`, `yarn lint:check`, lecture
intégrale de `import_osm.rs` (3009 lignes) et des CLIs d'import, inventaire grep exhaustif des
références AQ, revue de `combined/queries.rs`, des migrations TS, du frontend et des docs.

**Convention de travail (voir règles Chaire Mobilité)**: chaque section ci-dessous devrait être une
PR distincte et petite, avec des commits séparés par étape. Ne pas tout faire dans une seule PR.

---

## 1. 🔴 Critique — à corriger avant tout le reste

### 1.3 StatCan ODA: perte silencieuse de batch en cas d'échec d'insertion

**Fichier:** `rust/backend/src/cli/import_stat_can_oda.rs` ~L414–444

`records.clear()` est appelé même quand l'insertion du batch a échoué (log `println!("ERROR...")`
puis on continue) → le batch est perdu silencieusement et l'import se termine en `Ok(())`.

- [ ] Ne vider `records` qu'après un commit réussi; sinon retourner une erreur ou implémenter un
      retry

### 1.5 Confirmations interactives bloquantes sans mode non-interactif

**Fichiers:** `import_osm.rs` L157–168, L231–243; `street_validator.rs` L134–149;
`osm/data_checker.rs` L23–26

`prompt_user_confirmation` lit `stdin`. En CI/cron sans TTY, ça bloque ou lit EOF → annulation
silencieuse de l'import. Aucun flag `--yes`/`--force` sur `import-osm`.

- [ ] Ajouter un flag `--yes` / `--force` à tous les CLIs qui prompt une confirmation (fait pour
      `import-rqa` seulement)
- [ ] Détecter `!stdin().is_terminal()` sans `--yes` → erreur explicite plutôt qu'un blocage silencieux

## 2. 🟠 Important

### 2.1 Architecture / duplication CLI d'import

- [ ] **Découper `import_osm.rs` (2290 lignes ; les rues sont déjà dans `db/openstreetmap/streets_import.rs`)** en modules dans `rust/backend/src/cli/osm/`
      (actuellement quasi vide: juste `mod.rs` + `data_checker.rs` qui n'est même pas appelé par
      `street_validator.rs`). Découpage proposé:
      `options.rs`, `overpass_queries.rs`, `overpass_client.rs`, `parse_streets.rs`,
      `parse_addresses.rs`, `geojson.rs`, `db_streets.rs`, `db_addresses.rs`, `db_delete.rs`,
      `import.rs` (orchestration courte)
- [ ] Unifier `street_validator.rs` (import streets+addresses avec ses propres prompts) et
      `osm/data_checker.rs` (streets seulement, prompts différents, jamais appelé) — deux UX
      divergentes pour le même besoin
- [ ] Extraire un module commun `cli/import_common.rs` partagé par les 5 importeurs
      (dgeq, osm, stat_can_oda, quebec_odonyms, quebec_municipalities): `test_database_connection`,
      `truncate_tables`, progress bar, confirmation, résumé de fin d'import — actuellement copié-collé
      ~5 fois
- [ ] DGEQ: 8 fichiers (`dgeq/*.rs`) quasi identiques (mrcs ≈ postal_codes à renommage près,
      ~250 lignes chacun, ~2000 lignes de template) — envisager une fonction générique paramétrée par
      nom de table/type CSV plutôt que la duplication
- [ ] Overpass: passer de GET à POST (`data=...`) pour éviter les limites de longueur d'URL sur les
      polygones, ajouter des retries avec backoff sur 429/504/timeout, harmoniser `[timeout:N]` sur
      toutes les requêtes QL (POST déjà fait pour `fetch_overpass`; retries et `[timeout:N]` restent)
- [ ] `import_osm.rs`: suppression d'adresses obsolètes en N+1 (`DELETE ... WHERE
      osm_id = $1` par ligne) — batcher en `WHERE osm_id = ANY($1)`
- [ ] `survey_address_matcher.rs`: une requête SQL par adresse du CSV (N+1) — précharger en
      mémoire par municipalité ou batcher `WHERE (mun, street, civic) IN (...)`
- [ ] `bin/import_osm.rs` L82: `municipality_code.map(|s| s.parse::<i32>().unwrap())` — panique au
      lieu d'une erreur clap propre; utiliser `value_parser` de clap
- [ ] `parse_street.rs`: `municipality_code = 1` hardcodé, fausse la normalisation pour les
      rues à discriminateur — ajouter un vrai flag `--municipality-code`
- [ ] `street_validator.rs`: plusieurs `process::exit` et `.unwrap()` sur `Option` — rendre testable, remplacer par `Result` propagé jusqu'au `main`

### 2.2 `combined/queries.rs` (1807 lignes) — cœur du système à découper avant d'ajouter RQA

Le mapping `PgRow → CombinedStreet` est dupliqué 3× (L525-567, L604-640, L1761-1797) sans `FromRow`
ni helper commun. Découpage proposé:

| Module cible                        | Contenu                                                                               |
| ----------------------------------- | ------------------------------------------------------------------------------------- |
| `combined/streets_crud.rs`          | `insert/upsert_combined`, `get_combined_*`, `delete_combined_by_normalized`           |
| `combined/validations_queries.rs`   | CRUD `CombinedStreetValidation`                                                       |
| `combined/street_status_queries.rs` | ignore / error / missing_discriminator / clear                                        |
| `combined/osm_sync_queries.rs`      | sync noms OSM, cleanup validations obsolètes                                          |
| `combined/row_mappers.rs`           | `fn combined_street_from_row(row: &PgRow) -> CombinedStreet` — **à faire en premier** |

- [ ] `address_queries.rs`: 5 fonctions `fetch_{dgeq,pr,rqa,osm,oda}_addresses` quasi
      identiques — factoriser

### 2.4 Config de normalisation dupliquée (violation directe de la règle "config centralisée")

- [ ] `utils/street_names.rs`: liste `french_determinants` codée en dur alors que
      `STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL` existe déjà dans `shared/config.rs`

### 2.6 Code mort

- [ ] `combined_addresses_queries.rs` `insert_join_table_records` marqué `#[allow(dead_code)]` —
      supprimer si vraiment mort, sinon retirer l'attribut et l'utiliser/tester
- [ ] `survey_address_matcher.rs` — champ `count` de `AddressMatchResult::Multiple` jamais lu
      (warning clippy `dead_code`) — soit l'utiliser dans le message d'erreur/affichage, soit le retirer

### 2.7 Couverture de tests — trous principaux

- [ ] **Quebec Odonyms**: aucun test d'intégration DB/CLI (le README l'admet déjà)
- [ ] **Actions de validation combined** (`keep`/`replace`/`edit`/`ignore`): logique métier
      seulement mockée, TODO.md L20-21 toujours ouverts ("test edit action", "add tests to actions and
      db queries")
- [ ] **Import CLI municipalities/odonyms**: pas de test d'intégration bout-en-bout
- [ ] Référence de qualité à suivre: `stat_can_oda_integration_tests.rs`

### 2.8 Backend TypeScript — code mort d'un autre projet

- [ ] `backend/src/__tests__/dummy.test.ts` — seul test vitest du backend, c'est un placeholder;
      couverture réelle ≈ 0

### 2.9 Migrations TypeScript — bugs indépendants d'AQ

- [ ] `onUpdateTrigger` redéfini localement dans Property Registry
      `2025_004_createPropertyRegistryTables.ts` (la copie AQ a disparu avec AQ) au lieu de réutiliser `backend/src/db/functions.ts` /
      `db/utils/onUpdateTimestampFunction.ts` qui existent déjà — deux points d'entrée pour la même
      logique

---

## 3. 🟡 Mineur

### 3.1 Clippy (`cargo clippy --workspace --all-targets --all-features`)

- [ ] `mappers/property_registry_mapper.rs` — `.clone()` inutile sur `Option<Point>` (Copy)
- [ ] `utils/canada_post.rs` — `map_or(true, ...)` → `is_none_or(...)`
- [ ] `utils/property_registry_matcher.rs` — implémenter `Default` pour `PropertyRegistryMatcher`
- [ ] `utils/property_registry_matcher.rs:434` — `.contains(&"Property Registry".to_string())` →
      `.contains(&"Property Registry")`
- [ ] `utils/street_names.rs` — `.to_string()` inutile, utiliser `.as_ref()`
- [ ] `cli/address_validation/tests.rs:2` — `mod tests` dans un fichier déjà nommé `tests.rs`
      (module_inception)
- [ ] `cli/import_osm.rs` (tests) — `123 as i32` → `123_i32`
- [ ] `cli/street_validation/actions/search.rs` — `assert!(true)` / `assert!(false, ...)` →
      retirer / remplacer par `panic!()`/`unreachable!()`
- [ ] `db/dgeq/queries.rs` — fonctions définies après un `mod tests` — déplacer avant
- [ ] `tests/stat_can_oda_integration_tests.rs` — imports redondants (`use chrono;`, `use
tempfile;`), `vec![...]` remplaçable par des tableaux (L187, L357, L500)
- [ ] `tests/street_name_validation_integration_tests.rs:296` — `.len() >= 1` → `!is_empty()`
- [ ] `utils/property_registry_matcher.rs:618` — `== false` → `!(...)`
- [ ] `db/property_registry/connection.rs` (tests) — `format!("...")` sans interpolation →
      `.to_string()`

### 3.3 Documentation désynchronisée

- [ ] `Methodology-Addresses.md` / `.fr.md` parlent d'une "Ignored streets table" / "Table des rues
      ignorées" alors que ce sont des flags `is_ignored` sur les tables existantes
- [ ] Typos: `Methodology-Addresses.md` ("publicy"), `2025_008_createCombinedAddressesTables.ts`
      (caractère parasite dans un commentaire) et nom de join table mal orthographié
      (`prIdProvincs…`)

### 3.4 Autres

- [ ] `import_osm.rs`: `unwrap_or(0)` sur id/lat/lon manquants crée de faux nœuds `way/0`
      plutôt que de skip/logger l'anomalie
- [ ] `import_osm.rs`: fichier de résumé (`osm_import.summary.log`) toujours écrit même sans
      `--output-file` demandé
- [ ] `import_osm.rs`: doc du module mentionne le support par "nom de municipalité" qui n'est plus
      implémenté
- [ ] `import_stat_can_oda.rs`: `count_lines` via l'appel externe `wc` — portabilité (ne
      fonctionne pas nativement sur Windows)
- [ ] Conventions de nommage des getters de table incohérentes entre sources (`get_*_table` vs
      `get_table_name`/`get_full_table_name` pour ODA, `get_official_table` pour QO,
      `get_property_registry_table` pour PR) — harmoniser au fil des refactors ci-dessus, pas dans une
      PR dédiée

---

## 4. Plan de migration Adresses Québec (AQ) → RQA

### 4.3 Opportunité: chevauchement avec Property Registry (rôle foncier)

Le RQA introduit `code_utilisation` et `matricule_unite_evaluation`, qui recoupent directement les
données déjà importées depuis le **rôle foncier** (`property_registry`, qui a son propre
`code_utilisation` et matricule/`id_provinc`). À évaluer: est-ce que RQA peut _remplacer_ certains
usages actuels du matching avec `property_registry_matcher.rs`, ou juste enrichir/valider en
croisé?

- [ ] Étudier si `matricule_unite_evaluation` (RQA) == matricule (PR) permet un lien direct fiable
      sans passer par `property_registry_matcher.rs` (actuellement basé sur adresse+plage de civiques)

### 4.4 Inventaire des fichiers à supprimer (AQ pur)

**Rust:**

- [ ] `rust/backend/tmp/66023_streets_adresses_quebec.csv` (déjà non versionné — voir note ci-dessous)

**TypeScript:**

**Legacy (si nettoyage souhaité, moins urgent):**

- [ ] `legacy/0_importGeobatiData.js`, `legacy/src/addresses/getAndValidateAddressesFromGeoBati.js`,
      `legacy/src/streetNames/getAndValidateStreetNamesFromGeoBati.js`,
      `legacy/src/knex/fetchGeobatiAddressesByMunicipalityCode.js` et références `is_in_geobati`

> ⚠️ Ne pas supprimer `legacy/` sans confirmation explicite — hors périmètre probable de cette
> migration, à traiter séparément si souhaité.
