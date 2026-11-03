# Audit complet du repo — juillet 2026

Mise à jour novembre 2026 : points vérifiés contre le code ; les points faits ou obsolètes sont cochés.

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

## 0. Résumé exécutif

| Sévérité     | # items | Thème dominant                                                                                             |
| ------------ | ------- | ---------------------------------------------------------------------------------------------------------- |
| 🔴 Critique  | 6       | Bug géométrique de données (lat/lon inversés OSM), incohérences d'état DB, dette AQ tissée dans `combined` |
| 🟠 Important | ~20     | Fichiers géants (1800/3000 lignes), duplication inter-CLI, tests manquants, migration AQ→RQA               |
| 🟡 Mineur    | ~25     | Clippy, ESLint, docs désynchronisées, code mort                                                            |

Le point le plus urgent n'est **pas** lié à AQ/RQA: c'est un **bug de géométrie** dans
`import_osm.rs` qui inverse latitude/longitude pour toutes les rues OSM déjà importées.

---

## 1. 🔴 Critique — à corriger avant tout le reste

### 1.1 ✅ Lat/lon inversés dans les géométries de rues OSM — RÉSOLU (branche `remove-osm-street-geometry`)

**Statut: fait.** La géométrie des rues OSM (colonne `geog`, type `LineString`) a été entièrement
retirée plutôt que corrigée — voir justification ci-dessous, toujours pertinente comme trace de
décision. Changements: `rust/shared/src/types/openstreetmap_streets.rs` (retrait du champ `geog`
sur tous les structs de rue + `parse_wkt_linestring` mort), `rust/backend/src/cli/import_osm.rs`
(plus de construction de `nodes`/`points`, `create_street_record` sans géométrie, `INSERT`/`ON
CONFLICT` sans `geog`, requêtes Overpass simplifiées sans `>; out body;`),
`rust/backend/src/db/openstreetmap/queries.rs` (SELECT sans `geog`), migration
`backend/src/db/openStreetMap/migrations/2025_005_dropStreetsGeography.ts` (drop colonne). Les
adresses OSM (`Point`) ne sont pas touchées.

**Géométrie rétablie** pour la validation géographique avec le RQRR (migration
`2026_006_addStreetsGeography.ts`): l'import demande `out geom` à Overpass et écrit le WKT en
ordre `lon lat` (`line_wkt` dans `rust/backend/src/db/openstreetmap/streets_import.rs`, testé).

**Fichier:** `rust/backend/src/cli/import_osm.rs`

Le HashMap de nœuds est construit `(lat, lon)`:

```878:885:rust/backend/src/cli/import_osm.rs
    let nodes: HashMap<i64, (f64, f64)> = elements
        .iter()
        .filter(|e| e["type"].as_str().unwrap_or("") == "node")
        .filter_map(|node| {
            let id = node["id"].as_i64()?;
            let lat = node["lat"].as_f64()?;
            let lon = node["lon"].as_f64()?;
            Some((id, (lat, lon)))
```

mais `create_street_record` déstructure les points comme `(lon, lat)`:

```1891:1896:rust/backend/src/cli/import_osm.rs
    let coords = points
        .iter()
        .map(|(lon, lat)| Coord { x: *lon, y: *lat })
        .collect();
```

Résultat: `Coord.x` reçoit la **latitude** et `Coord.y` la **longitude** → toutes les géométries
`LineString` de rues OSM importées sont inversées (x/y swap). Les **adresses** OSM, elles, sont
correctes (`create_address_record` prend `lat, lon` nommés explicitement et fait
`Point::new(lon, lat)`).

**Vérification faite: cette géométrie n'est consommée par AUCUN code de production.**

- `db/openstreetmap/queries.rs::fetch_osm_streets_by_municipality_code` est la seule fonction qui
  relit `geog` (`ST_AsText(s.geog)`) — elle n'est appelée que par
  `tests/openstreetmap_integration_tests.rs`, jamais par le CLI de validation
- `street_validation/data_fetcher.rs` utilise une fonction différente,
  `fetch_streets_by_municipality_code`, qui retourne `OsmStreet { municipality_code, street_name,
alt_names, osm_ids }` — **aucun champ géométrie**. La validation des noms de rue ne touche jamais
  à `geog`
- Frontend: pas de carte branchée sur les rues OSM (le CSS Leaflet / images `poi_*.png` présents
  dans `frontend/src/` sont des vestiges d'un autre projet, voir 2.8)
- Seul usage interne: `import_osm.rs:1231` (`NOT ST_Equals(...)` dans le `ON CONFLICT`) sert
  uniquement à éviter un `UPDATE` inutile lors d'une réimportation — pas une donnée consommée en aval

**Décision retenue: ne plus stocker la géométrie des rues OSM plutôt que corriger le swap.**
Overpass reste la source de vérité et se re-fetch à volonté (`--relation-id` /
`--municipality-code`) si un besoin spatial apparaît un jour. Ça élimine la classe de bug
complètement au lieu de la corriger, et simplifie le schéma (règle "simplicité d'abord").

- [x] Retirer la colonne `geog` de `openstreetmap_streets` (migration
      `2025_005_dropStreetsGeography.ts`, `down()` la recrée pour rollback)
- [x] `import_osm.rs`: plus de construction de `nodes`/`points` pour les rues, `create_street_record`
      sans géométrie, `ON CONFLICT ... ST_Equals` retiré
- [x] `rust/shared/src/types/openstreetmap_streets.rs`: champ `geog` retiré de tous les structs de
      rue (`OpenStreetMapStreetRecord`, `DbOpenStreetMapStreetRecord`, `OsmStreetWithId(Db)`,
      `OsmStreetWithIdAndTags(Db)`) + `parse_wkt_linestring` mort retiré. Les adresses OSM
      (`openstreetmap_addresses.rs`) gardent leur `geog: Option<Point>`, non touché
- [x] `fetch_osm_streets_by_municipality_code` conservée (toujours utile pour debug/tests) mais ne
      sélectionne plus `geog`
- [x] Requêtes Overpass streets simplifiées: `out body; >; out body;` → `out body;` (plus besoin des
      nœuds membres des `way`) pour `build_streets_query_by_{relation_id,municipality_code,polygon}`
- [x] Si un futur outil de résolution de discriminateurs par segment (TODO.md, section géo) a besoin
      de tracés de rues, ce sera plus probablement basé sur AQ/RQA (qui distinguent gauche/droite) —
      noter cette décision pour ne pas la redécouvrir plus tard (reste ouvert, hors scope de ce fix) — obsolète : AQ retiré, la géométrie OSM est rétablie et la validation géographique se fait avec le RQRR

### 1.2 Suppression/troncature avant fetch réussi → état DB incohérent en cas d'échec partiel

**Fichier:** `rust/backend/src/cli/import_osm.rs` L249–365

L'ordre actuel est: (1) truncate/delete municipalité → (2) fetch+insert streets (transaction A) →
(3) fetch+insert addresses (transaction B). Si Overpass échoue au milieu (timeout, HTTP 429, JSON
invalide) sur les addresses après que les streets ont réussi, les données de la municipalité sont
détruites/partielles sans rollback global, et le message final peut laisser croire à un succès.

- [x] Ne truncater/delete qu'après avoir récupéré les deux payloads Overpass avec succès (ou
      passer par une table de staging + swap atomique)
- [x] Ne jamais afficher "Import completed successfully!" si une des deux étapes a échoué (les erreurs remontent par `?` avant le message)

### 1.3 StatCan ODA: perte silencieuse de batch en cas d'échec d'insertion

**Fichier:** `rust/backend/src/cli/import_stat_can_oda.rs` ~L414–444

`records.clear()` est appelé même quand l'insertion du batch a échoué (log `println!("ERROR...")`
puis on continue) → le batch est perdu silencieusement et l'import se termine en `Ok(())`.

- [ ] Ne vider `records` qu'après un commit réussi; sinon retourner une erreur ou implémenter un
      retry

### 1.4 DGEQ: `SET session_replication_role = 'replica'` appliqué au pool, hors transaction

**Fichiers:** `rust/backend/src/cli/dgeq/municipalities.rs` L61–67 (et 6 autres modules dgeq, sauf
`addresses.rs` qui est asymétrique et ne reset que `origin`)

Effet de **session** posé sur une connexion prêtée par le pool partagé. En cas de panic ou de
retour anticipé avant le reset (`origin`, L147), la connexion recyclée par le pool garde les
contraintes FK désactivées pour d'autres requêtes non liées à cet import.

- [x] Utiliser une connexion dédiée hors pool partagé pour ce genre d'opération, ou garantir le
      reset via un guard RAII (`Drop`)/`try/finally` équivalent, ou éviter `session_replication_role`
      au profit d'un ordre d'insertion FK-safe / contraintes `DEFERRABLE` — fait : `SET LOCAL` dans la
      transaction, annulé au commit ou au rollback

### 1.5 Confirmations interactives bloquantes sans mode non-interactif

**Fichiers:** `import_osm.rs` L157–168, L231–243; `street_validator.rs` L134–149;
`osm/data_checker.rs` L23–26

`prompt_user_confirmation` lit `stdin`. En CI/cron sans TTY, ça bloque ou lit EOF → annulation
silencieuse de l'import. Aucun flag `--yes`/`--force` sur `import-osm`.

- [ ] Ajouter un flag `--yes` / `--force` à tous les CLIs qui prompt une confirmation (fait pour
      `import-rqa` seulement)
- [ ] Détecter `!stdin().is_terminal()` sans `--yes` → erreur explicite plutôt qu'un blocage silencieux

### 1.6 Dette "AQ" tissée dans `combined` — bloquant pour l'intégration de RQA

`aq_name` / `is_in_aq` / `aq_idunite` / `related_to_aq` sont dispersés dans les types, les requêtes
et **toutes** les actions du CLI de validation (`keep`, `edit`, `replace`, `add_alternate`,
`search`, `future`, `error`). Voir section 4 (migration AQ → RQA) pour le détail complet et le plan.

---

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
- [x] `import_osm.rs` L1004-1012: `SELECT id, osm_id FROM streets_table` sans `WHERE
municipality_code = $1` charge toute la table pour les tags localisés — filtrer ou utiliser
      `RETURNING id, osm_id` sur l'insert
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

### 2.3 Autres fichiers trop longs (règle projet: fichiers courts, un concept par fichier)

| Fichier                                                       |    Lignes | Découpage suggéré                                                                                                            |
| ------------------------------------------------------------- | --------: | ---------------------------------------------------------------------------------------------------------------------------- |
| `shared/src/config.rs`                                        |      1154 | `config/street_generics.rs`, `determinants.rs`, `orientations.rs`, `canada_post_abbrevs.rs`, `latin.rs`, `env.rs` + `mod.rs` |
| `utils/canada_post.rs`                                        |      1098 | `canada_post/client.rs`, `parsing.rs`, `types.rs`, `tests.rs`                                                                |
| `cli/import_quebec_odonyms.rs`                                |       811 | idem                                                                                                                         |
| `cli/import_stat_can_oda.rs`                                  |       865 | idem                                                                                                                         |
| `types/quebec_municipalities.rs` / `openstreetmap_streets.rs` | 881 / 825 | séparer types CSV / DB / géométrie                                                                                           |
| `db/property_registry/queries.rs`                             |       665 | `matching_queries.rs` vs `search_queries.rs`                                                                                 |
| `cli/address_validation/canada_post_formatting.rs`            |       753 | —                                                                                                                            |

### 2.4 Config de normalisation dupliquée (violation directe de la règle "config centralisée")

- [ ] `utils/street_names.rs`: liste `french_determinants` codée en dur alors que
      `STREET_DETERMINANTS_NORMALIZED_BY_ORIGINAL` existe déjà dans `shared/config.rs`
- [x] `utils/street_names.rs` L121-145: `resolve_abbreviated_orientation` hardcode N/S/E/O alors
      que `config.rs:303-529` a déjà `ORIENTATIONS_ABBREVIATED` / `REPLACE_ORIENTATIONS_MAP`

### 2.5 Tests non parallélisables (TODO.md L12, toujours ouvert)

- [x] Chaque `*/connection.rs` (dgeq, osm, stat*can_oda, etc. — 8 sources) mute des variables
      d'environnement globales (`env::set_var("DB_HOST", ...)`, `DB*\*\_SCHEMA`) dans les tests, forçant
`--test-threads=1`dans`package.json`. Remplacer par une isolation par test (config injectée,
pas de mutation d'env globale) pour paralléliser `cargo test` — obsolète : les `connection.rs` ne mutent plus l'env (seuls les tests de `shared/config.rs` le font) ; `--test-threads=1` reste à revoir

### 2.6 Code mort

- [x] `mappers/quebec_municipalities_mapper.rs` (505 lignes) — jamais utilisé; l'import CLI utilise
      `db/quebec_municipalities/mappers.rs` à la place. Supprimer ou fusionner — obsolète : fichier supprimé
- [x] `get_pool()` par source de données — mort en prod (tout passe par `db::get_shared_pool`),
      utilisé seulement par 1-2 tests; signature incohérente (`combined` retourne `Result`, les autres
      non) — supprimer ou harmoniser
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

- [x] `backend/src/routes/plotGenerators/*.ts` (generateHistogram, generateBoxPlot,
      generateDistanceHistogram, generateMultiSourceDistanceHistogram): requêtes sur une table `pois`,
      `DB_DECLARED_SCHEMA`, mentions Google/Overture/"telephonic interviewer" — **sans rapport avec
      address_integrator**, et aucun serveur Express (`server.ts`) ne les expose actuellement.
      Décider: supprimer ce dossier, ou le documenter clairement comme legacy/expérimental s'il sert
      encore à autre chose
- [x] Injection dans script R via `exec()` avec des valeurs interpolées sans échappement
      (`generateHistogram.ts:30-31`, `generateBoxPlot.ts:39-40`, et les 2 fichiers "distance") — si ce
      code est gardé, corriger avant de le brancher sur une vraie route — obsolète : `plotGenerators` supprimé
- [x] `generateBoxPlot.ts:38` référence `boxplot.R` (minuscule) alors que le fichier réel est
      `boxPlot.R` — cassera sur un FS case-sensitive (Linux/CI) — obsolète : `plotGenerators` supprimé
- [ ] `backend/src/__tests__/dummy.test.ts` — seul test vitest du backend, c'est un placeholder;
      couverture réelle ≈ 0

### 2.9 Migrations TypeScript — bugs indépendants d'AQ

- [x] `backend/src/db/adressesQuebec/migrations/2025_006_createStreetNamesView.ts` L85-86 vs L108:
      le `down()` supprime un index différent de celui créé par `up()` (`idx_..._municipality_code` créé,
      `idx_..._code` supprimé) — bug de rollback, à corriger si la table est gardée le temps de la
      migration, sinon disparaît avec AQ — obsolète : `backend/src/db/adressesQuebec/` supprimé
- [x] Incohérence `hasTable`: `2025_003_createAqGeo.ts` skip si la table existe déjà,
      `2025_004_createAqGeobati.ts` essaie de créer sans ce garde — échoue si le schéma a déjà été
      importé une fois — obsolète : migrations AQ supprimées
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
- [x] `tests/adresses_quebec_db_tests.rs:202` — idem `vec!` → tableau (deviendra caduc avec la
      suppression d'AQ) — obsolète : fichier supprimé avec AQ
- [ ] `tests/street_name_validation_integration_tests.rs:296` — `.len() >= 1` → `!is_empty()`
- [ ] `utils/property_registry_matcher.rs:618` — `== false` → `!(...)`
- [ ] `db/property_registry/connection.rs` (tests) — `format!("...")` sans interpolation →
      `.to_string()`

### 3.2 ESLint (`yarn lint:check` — 48 erreurs, 16 warnings)

- [x] `backend/src/routes/plotGenerators/generateDistanceHistogram.ts` (indentation + quotes,
      lignes 27-54) et `generateMultiSourceDistanceHistogram.ts` (lignes 26-100) — probablement pas
      passés par `yarn format` après une édition. Lancer `yarn format` (voir aussi 2.8: envisager de
      supprimer ces fichiers plutôt que de les formatter s'ils sont vraiment du code mort) — obsolète : `plotGenerators` supprimé
- [x] `any` non typés: `generateBoxPlot.ts:10,39,40`, `generateHistogram.ts:6,30,31`,
      `generateMultiSourceDistanceHistogram.ts:134-138`, `statTypes.ts:11` — obsolète : fichiers supprimés

### 3.3 Documentation désynchronisée

- [x] `README.md` (L8, 80, 85, 99-105, 175-176, 199-202) et `Methodology.md` (L13-14) décrivent
      encore les "8 sources" avec Adresses Québec/GéoBâti comme source #3 — à mettre à jour avec RQA
      (voir section 4)
- [ ] `Methodology-Addresses.md` / `.fr.md` parlent d'une "Ignored streets table" / "Table des rues
      ignorées" alors que ce sont des flags `is_ignored` sur les tables existantes
- [ ] Typos: `Methodology-Addresses.md` ("publicy"), `2025_008_createCombinedAddressesTables.ts`
      (caractère parasite dans un commentaire) et nom de join table mal orthographié
      (`prIdProvincs…`)
- [x] `backend/src/db/adressesQuebec/schemaAdressesQuebec.sql` désynchronisé des migrations réelles
      (manque `street_name_left/right`, `code_int_left/right` ajoutés après coup) — sans objet si AQ est
      supprimé, sinon à corriger avant — obsolète : AQ supprimé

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

### 4.1 Contexte RQA (nouveau référentiel)

Structure confirmée via le [Guide d'utilisation du RQA](https://www.donneesquebec.ca/recherche/dataset/referentiel-quebecois-des-adresses)
(MRNF, v1.1, 2026):

- **1 fichier plat** (`RQA.csv`/`.gpkg`) au lieu du couple routes(LineString)/adresses(GéoBâti)
  actuel d'AQ — le RQA est **adresse-centrique**, chaque ligne a déjà tous les composants
  d'odonyme dénormalisés (plus besoin de jointure route↔adresse)
- **1 fichier CSV séparé `Odonymes_renvois`** pour le suivi des renommages de rues (avec
  `renvoi_seqodo` / `renvoi_specifique_odonyme`), un peu comme `quebec_odonyms` actuellement
- Mise à jour **mensuelle**, licence **CC-BY 4.0**, projection **NAD83(SCRS) / EPSG:4617**
- Colonnes clés nouvelles sans équivalent AQ: `identifiant_unique_adresse` (PK stable),
  4 formes d'odonyme recomposé (`normal`/`court`/`long`/`tri`), `date_creation`/`date_modification`/
  `date_fin`/`date_diffusion_version`, `adresse_formatee`, `matricule_unite_evaluation`,
  `code_utilisation`, hiérarchie administrative complète (région admin, MRC, communauté
  métropolitaine)

### 4.2 Mapping de colonnes AQ (actuel) → RQA (proposé)

| AQ (`aq_geobati_aq_adresses` + jointure `aq_geo_aq_routes`) | RQA                                                                                                                                                                     |
| ----------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `idadr`                                                     | `identifiant_unique_adresse`                                                                                                                                            |
| `datemodif`                                                 | `date_modification` (+ nouveaux: `date_creation`, `date_fin`, `date_diffusion_version`)                                                                                 |
| `nocivq`                                                    | `numero_municipal`                                                                                                                                                      |
| `nocivqsuf`                                                 | `numero_municipal_suffixe`                                                                                                                                              |
| `nounite` / `typeadr` (table `unites`)                      | `numero_unite` / `type_unite`                                                                                                                                           |
| `codemun`                                                   | `code_municipalite` (+ noms/hiérarchie déjà dans `quebec_municipalities`)                                                                                               |
| `codearr`                                                   | `code_arrondissement`                                                                                                                                                   |
| `seqodo`                                                    | `seqodo`                                                                                                                                                                |
| `gaodogener`/`drodogener`... (routes, gauche/droite)        | `generique_odonyme`, `particule_odonyme`, `specifique_odonyme`, `point_cardinal_odonyme` (**un seul jeu par adresse, plus de gauche/droite**)                           |
| `gaododiscr`                                                | `discriminant_odonyme`                                                                                                                                                  |
| `gaodotopos`                                                | `odonyme_officiel_ctop`                                                                                                                                                 |
| `categorie`                                                 | `categorie`                                                                                                                                                             |
| `nolot`                                                     | `numero_lot`                                                                                                                                                            |
| `nosqnocivq`                                                | `nosqnocivq`                                                                                                                                                            |
| `caractadr`                                                 | `caracteristique_adresse`                                                                                                                                               |
| `nbunite`                                                   | `nombre_unite`                                                                                                                                                          |
| `idrte` / `coterte`                                         | `identifiant_reseau_routier` / `cote_route`                                                                                                                             |
| `qualif`                                                    | `qualite_positionnement_geometrique`                                                                                                                                    |
| `etat`                                                      | `etat` (valeurs différentes: Certifiée/Non certifiée/**Détruite** — nouveau)                                                                                            |
| `geog`                                                      | `longitude`/`latitude` séparés                                                                                                                                          |
| CP (jointure `aq_geo_aq_codes_postaux`)                     | `code_postal` inline, plus de jointure                                                                                                                                  |
| — (nouveau)                                                 | `code_utilisation`, `matricule_unite_evaluation`, `renvoi_seqodo`, `renvoi_specifique_odonyme`, `adresse_formatee`, `odonyme_recompose_*` ×4, hiérarchie admin complète |

**Changement structurel important**: AQ modélisait les rues comme des **segments de route** avec
generic/specific/orientation **distincts à gauche et à droite** (`gaodo*` vs `drodo*`), utile pour
gérer les cas où le nom diffère des deux côtés d'une limite municipale (item TODO.md L15). Le RQA
étant adresse-centrique, cette distinction gauche/droite **disparaît explicitement** — l'item
TODO.md L15 ("Deal with street names that are different left and right on municipal boundaries")
devient probablement obsolète ou doit être repensé entièrement avec RQA.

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

- [x] `rust/backend/src/db/adresses_quebec/` (connection.rs, queries.rs)
- [x] `rust/backend/src/mappers/adresses_quebec_routes_mapper.rs`
- [x] `rust/shared/src/types/adresses_quebec_routes.rs`, `adresses_quebec_addresses.rs`
- [x] `rust/backend/tests/adresses_quebec_db_tests.rs`
- [ ] `rust/backend/tmp/66023_streets_adresses_quebec.csv` (déjà non versionné — voir note ci-dessous)
- [x] Retirer les `pub mod`/re-exports dans `db/mod.rs`, `mappers/mod.rs`, `shared/types/mod.rs`,
      `shared/types/database_types.rs`, et l'entrée `[[test]]` dans `Cargo.toml`

**TypeScript:**

- [x] `backend/src/db/adressesQuebec/` en entier (setup.ts, connection.ts, knexfile.ts,
      schemaAdressesQuebec.sql, setupAdressesQuebec.md, `AqGuideUtilisateurs2025.pdf`, migrations
      2025_002 à 2025_006)
- [x] `backend/src/db/combined/migrations/2025_005_createAdressesQuebecAddressesView.ts` — obsolète : migration déjà appliquée, conservée ; remplacée par `2026_011_replaceAdressesQuebecWithRqa`
- [x] Scripts `package.json`: `setup:adressesQuebec(:test)`, `migrate:adressesQuebec(:test:rollback)`,
      et leur retrait des chaînes `setup:db` / `migrate` / `migrate:test`
- [x] `.env.example` / `.env`: variables `DB_ADRESSES_QUEBEC_*`

**Legacy (si nettoyage souhaité, moins urgent):**

- [ ] `legacy/0_importGeobatiData.js`, `legacy/src/addresses/getAndValidateAddressesFromGeoBati.js`,
      `legacy/src/streetNames/getAndValidateStreetNamesFromGeoBati.js`,
      `legacy/src/knex/fetchGeobatiAddressesByMunicipalityCode.js` et références `is_in_geobati`

> ⚠️ Ne pas supprimer `legacy/` sans confirmation explicite — hors périmètre probable de cette
> migration, à traiter séparément si souhaité.

### 4.5 Inventaire des fichiers à MODIFIER (AQ mêlé à d'autres sources)

- [x] `rust/shared/src/types/combined_streets.rs` — renommer/remplacer `aq_name`, `is_in_aq`
- [x] `rust/shared/src/types/combined_street_validations.rs` — `related_to_aq`
- [x] `rust/shared/src/types/combined_addresses.rs` / `address_validation.rs` — `is_in_aq`,
      `aq_idunite`, `aq_idadrs`
- [x] `rust/backend/src/db/combined/queries.rs` — colonnes `aq_name`/`is_in_aq` dans tous les
      INSERT/SELECT/UPDATE (~L1544, ~L1685 et ailleurs) — **à faire en même temps que le découpage en
      modules de la section 2.2** pour ne pas toucher deux fois le même code
- [x] `rust/backend/src/db/combined/combined_addresses_queries.rs`, `address_queries.rs`
      (`fetch_adresses_quebec_addresses`), `connection.rs` (`get_full_aq_addresses_view`)
- [x] Tout `rust/backend/src/cli/street_validation/**`: `models.rs` (entrée `DATA_SOURCES`
      `aq_geo_routes`/"AQ"), `data_fetcher.rs` (L185-222), `utils/display.rs`, `streets_iteration.rs`,
      `helpers.rs` (ordre de priorité d'affichage), `street_processing.rs`, `combine_data_manager.rs`,
      `export/csv_export.rs`, `actions/{keep,replace,edit,add_alternate,search,future,error}.rs`,
      `input/street_search.rs`
- [x] `rust/backend/src/cli/address_validation/display.rs`, `canada_post_formatting.rs`
- [x] `rust/backend/tests/street_validation_tests.rs` — fixtures `aq_geo_routes`/"AQ Geo Routes"
- [x] `backend/src/db/combined/migrations/2025_002_createCombinedStreetsTables.ts` (colonnes
      `aq_name` L108, `is_in_aq` L120, `related_to_aq` L205) et
      `2025_008_createCombinedAddressesTables.ts` (`is_in_aq` L119, FK `aq_idunite` L125-129, jointure
      `*_aq_idadr` L86, 233-255) — écrire une **nouvelle migration** qui renomme/remplace ces colonnes
      plutôt que d'éditer les migrations déjà appliquées en prod
- [x] `README.md`, `Methodology.md`, `.cursor/rules/project-rule.mdc`, `TODO.md` — mentions AQ à
      remplacer par RQA
- [x] `rust/backend/src/cli/street_validator_README.md`, `address_validator_README.md` — exemples
      avec AQ

### 4.6 Nouveau module RQA à créer (pattern à suivre)

L'import AQ actuel se fait **manuellement via `ogr2ogr` + SQL** (`setupAdressesQuebec.md`), sans
CLI Rust dédié. **Ne pas reproduire ce pattern pour RQA.** Le nouveau `import_rqa` devrait suivre le
pattern déjà standardisé de `import_quebec_odonyms` (le plus proche: 1 fichier adresses + 1 fichier
`Odonymes_renvois`, comme QO a ses odonymes officiels) ou `import_stat_can_oda` (1 gros CSV plat):

- [x] `rust/backend/src/cli/import_rqa.rs` + `rust/backend/src/bin/import_rqa.rs` — CLI clap avec
      `--file` (CSV RQA), `--odonymes-renvois-file`, `-b/--batch-size`, `--dry-run`, `-d/--truncate`,
      `--skip-db`, **`--yes`** (voir 1.5, ne pas reproduire l'absence de mode non-interactif)
- [x] `rust/shared/src/types/rqa.rs` (ou `rqa_addresses.rs` + `rqa_odonymes_renvois.rs`) — structs
      `RqaCsvRecord` / `DbRqaRecord` suivant le mapping de la section 4.2
- [x] `rust/backend/src/db/rqa/{connection,queries}.rs`
- [x] `rust/backend/src/mappers/rqa_mapper.rs` — obsolète : le mapping est fait dans `import_rqa.rs` (import GPKG)
- [x] `backend/src/db/rqa/{setup.ts,connection.ts,knexfile.ts,migrations/}` (template: copier la
      structure actuelle de `backend/src/db/adressesQuebec/` **avant** de la supprimer, comme référence)
- [x] Nouvelle migration `combined` ajoutant les colonnes RQA équivalentes (`rqa_name`/`is_in_rqa`
      ou noms définitifs à valider) — dans la **même PR** que le retrait des colonnes AQ si possible,
      ou immédiatement après
- [x] Tests d'intégration `rust/backend/tests/rqa_db_tests.rs` (référence qualité:
      `stat_can_oda_integration_tests.rs`)
- [x] Mettre à jour `street_validation/models.rs` (`DATA_SOURCES`) et toutes les actions CLI listées
      en 4.5 pour la nouvelle source "RQA" au lieu de "AQ Geo Routes"

### 4.7 Ordre de PR suggéré pour la migration AQ → RQA

Conformément à la règle "PRs les plus petites possibles":

1. PR: corriger le bug lat/lon OSM (1.1) — indépendant, urgent, à merger en premier
2. PR: télécharger un échantillon RQA réel, valider le mapping de colonnes de la section 4.2 contre
   les vraies données (l'échantillon "Échantillon RQA CSV" est disponible sur Données Québec) avant
   d'écrire le moindre code
3. PR: créer le squelette `import_rqa` (types + connection + migrations TS + CLI) **en parallèle**
   d'AQ, sans encore toucher `combined` — permet d'importer RQA dans une table à part pour
   comparaison avec AQ existant sur quelques municipalités
4. PR: migration `combined` ajoutant les colonnes RQA (sans encore retirer AQ)
5. PR: brancher `street_validation` sur RQA en plus d'AQ (les deux sources actives, pour comparer
   les résultats de validation avant de couper AQ)
6. PR: retirer AQ (tables, types, CLI, colonnes `combined`, docs) une fois RQA validé en production
   sur un échantillon de municipalités

---

## 5. Statut des items déjà ouverts dans `TODO.md` (racine)

| Item                                                           | Statut vérifié                                                                                                                       |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Add integration tests for all tables/import clis               | **Ouvert** — Quebec Odonyms n'a aucun test d'intégration; tests des actions combined (keep/edit/replace) incomplets                  |
| Fix rust tests `--test-threads=1`                              | **Ouvert** — cause identifiée: `env::set_var` dans les `connection.rs` de test (voir 2.5)                                            |
| Use a crate to convert geo types → WKT/PostGIS                 | **Ouvert** — toujours du parsing GeoJSON/WKT manuel                                                                                  |
| PR: accents incohérents / generic-number inversé               | **Partiel** — l'ordre generic/nombre est déjà testé; accents/casse incohérents encore ouverts                                        |
| Deal with left/right street names on municipal boundaries (AQ) | **À reconsidérer** — RQA n'a plus cette distinction gauche/droite (voir 4.2), l'item devient probablement obsolète avec la migration |
| Remove created_at/updated_at from types/queries                | **Ouvert**                                                                                                                           |
| Use alt_names array + OSM alt matching rules                   | **Ouvert** — colonne existe et utilisée en lecture, règles de validation absentes                                                    |
| Test edit action / validation / combined                       | **Ouvert**                                                                                                                           |
| Add tests to actions and db queries                            | **Ouvert**                                                                                                                           |
| Discriminator geo association (QGIS-like tool)                 | **Ouvert** (feature, hors scope audit)                                                                                               |
| OSM address data errors (municipalities not found, etc.)       | **Ouvert**                                                                                                                           |
| PR: ranges/suffixes matching                                   | **Ouvert** — code de matching existe (`property_registry_matcher.rs`), couverture de tests incomplète                                |

---

## 6. Ce qui est déjà bien fait (ne pas casser en refactorisant)

- Injection SQL: aucune trouvée — les données externes passent systématiquement par `.bind($n)`;
  seuls schéma/table (venant de l'env, pas de l'utilisateur) sont interpolés via `format!`
- `shared/config.rs` comme source unique de vérité est globalement respecté (2 exceptions notées en 2.4)
- User-Agent Overpass correctement identifié (`OVERPASS_USER_AGENT`)
- Découpage déjà propre de `street_validation/` (`actions/`, `input/`, `export/`) et de
  `address_validation` (mode `--confirm`/auto-save, chunks parallèles Canada Post)
- `stat_can_oda_integration_tests.rs` est une bonne référence de qualité de test à répliquer ailleurs
