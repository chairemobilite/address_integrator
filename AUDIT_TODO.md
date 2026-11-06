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

## 4. Plan de migration Adresses Québec (AQ) → RQA

### 4.3 Opportunité: chevauchement avec Property Registry (rôle foncier)

Le RQA introduit `code_utilisation` et `matricule_unite_evaluation`, qui recoupent directement les
données déjà importées depuis le **rôle foncier** (`property_registry`, qui a son propre
`code_utilisation` et matricule/`id_provinc`). À évaluer: est-ce que RQA peut _remplacer_ certains
usages actuels du matching avec `property_registry_matcher.rs`, ou juste enrichir/valider en
croisé?

Étude faite en novembre 2026 sur toute la province (RQA 2026, rôle foncier 2026): le lien est
`id_provinc` (PR, 23 caractères) = `code_municipalite` (RQA) || `matricule_unite_evaluation` (18).

- 5 335 235 adresses RQA: 3 438 212 avec un matricule (64 %), 1 850 680 sans, 46 343 `Inconnu` (27
  municipalités dont Montréal 44 478; importé comme NULL depuis `4aec04f`)
- 3 048 165 couples (municipalité, matricule): 2 923 986 trouvés exactement (95,9 %), 4 853 sous un
  autre code (0,16 %: territoires non organisés regroupés par MRC dans le PR, `NR960` pour
  `96902`, et Kanesatake évalué par Oka), 119 326 absents du PR (3,9 %)
- Absents: 1 à 2 % dans les grandes villes, mais plus de 50 % dans 46 municipalités (Saint-Jérôme
  78 %, Cap-Chat 98 %, Saint-Alphonse-Rodriguez 90 %): le PR (rôle 2026 partout) a d'autres
  matricules pour les mêmes adresses, le RQA garde des matricules d'un rôle précédent
- Sur les 3 287 812 adresses RQA reliées: numéro civique dans les plages d'adresses du PR pour
  99,3 %, même `code_utilisation` pour 98,1 %; les autres sont surtout des civiques voisins de la
  même unité (58 pour 60, 1501 pour 1499) ou des lots de coin

---

## 5. Audit de novembre 2026

Méthode: fonctions publiques jamais nommées hors de leur définition (grep sur `rust/`), requêtes
dans des boucles, index en double et index jamais lus (`pg_indexes`, `pg_stat_user_indexes`),
exportations du frontend, fichiers de plus de 600 lignes. Un commit par point, pour pouvoir en
refuser un à la revue.

### 5.1 Code mort

Fonctions publiques appelées nulle part (ni code, ni tests), par groupe:

- Statuts de rue: `mark_street_ignored`, `mark_street_errored`, `mark_street_missing_discriminator`,
  `is_street_*`, `upsert_validation`, `get_validation_by_id`, `get_simplified_validation_by_id`,
  `get_orphaned_status_entries`, `get_unmatched_global_ignores`
- Ancienne validation de rue (CLI): `process_street_validation*`, `display_street_validation_results`,
  `display_counts_for_all_sources_and_missing_streets`,
  `get_sorted_streets_in_all_sources_and_with_missing_sources`, `select_municipality_interactive`,
  `process_add_alternate_action_with_match_number`
- Rôle foncier: `merge_addresses_with_property_registry`, `find_pr_records_near_point`,
  `fetch_pr_addresses_by_property_id`, `fetch_pr_records_by_municipality_code`,
  `search_pr_records_by_address_street`
- Canada Post: `cleanup_old_cache_entries`, `get_cache_stats`, `insert_cache_entry_with_transaction`,
  `is_fresh`, `format_for_canada_post`, `get_postal_info_for_address`, `validate_address`
- Getters et recherches: `get_full_*_table` (régions administratives, rues combinées ignorées, codes
  d'éléments, composantes d'odonymes), `get_connection_string` (3 copies), `search_streets_by_pattern`
  (3 copies), `get_municipality_by_sequence`, `get_combineds_simplified_by_municipality`
- Divers: `add_dgeq_reference`, `add_osm_id_reference`, `insert_combined_address`,
  `filter_existing_addresses`, `delete_existing_street_data`, `contains_civic_letter`,
  `is_numeric_range`, `is_suffix_range`, `get_abbreviation_from_lowercase`,
  `get_normal_from_lowercase`, constructeurs `with_*` et compteurs (`success_rate`,
  `valid_match_rate`, `no_match`) jamais appelés

TODO restants: `canada_post.rs` (le cache ne reçoit pas le résultat final de la validation),
`street_validation/models.rs` (coordonnées des autres sources), `property_registry/connection.rs`
(test qui ne peut pas tester le `OnceCell`, voir 5.2).

### 5.2 Tests sans valeur

Les tests des `db/*/connection.rs` (environ 500 lignes) vérifient que `config::get_env_value` renvoie
la variable qu'ils viennent de poser; les getters, mémorisés dans un `OnceCell`, ne sont jamais
testés. À supprimer, `get_env_value` étant testé une fois dans `shared`.

### 5.3 Doublons

- `deserialize_optional_point` (3 copies) et `serialize_optional_point` (2) dans `shared/src/types`:
  un module commun
- `combine_data_manager::clear_all_street_statuses` n'ajoute qu'un `println!` à la fonction du même
  nom de `street_status_queries.rs`
- `get_full_reported_table` dans `quebec_odonyms` et `rqrr`: même motif, à vérifier

### 5.4 Base de données

- Index en double: `property_registry` (`property_registry_geog_idx`,
  `property_registry_original_geog_idx`, recréé par chaque dump: à retirer dans `replaceFromDump.sh`),
  `dgeq.addresses` (`addresses_no_sequence_odonym_index`, `idx_addresses_odonym`), `dgeq.odonyms`
  (`idx_odonyms_municipality`, `odonyms_no_sequence_municipality_index`)
- Jamais lus depuis la remise à zéro des statistiques, à confirmer avant de supprimer:
  `rqa.addresses_geog_index` (359 Mo), `idx_pr_street_names_by_municipality_code_id_provincs`
  (315 Mo), `dgeq.sample_all_adresse_postale_ligne_1_idx` (181 Mo)

### 5.5 Performances

- `update_combined_address_geogs`: un `UPDATE` par adresse; un seul `UPDATE … FROM unnest(...)`
- `get_address_counts`: 5 requêtes par nom de rue (peu de noms par tronçon, peu prioritaire)
- Carte: environ 40 s pour 6 territoires; profiler (`EXPLAIN ANALYZE`) les requêtes de
  `matched_addresses.rs` avant de changer quoi que ce soit

### 5.6 Gros fichiers

À découper seulement si on y travaille: `shared/src/config.rs` (858 lignes avant les tests),
`utils/canada_post.rs` (845, réduit par 5.1), `combined/matched_addresses.rs` (711),
`street_validation/actions/menu.rs` (710), `frontend/src/components/CombinedStreets.tsx` (786).
