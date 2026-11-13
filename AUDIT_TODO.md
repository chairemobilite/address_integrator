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
exportations du frontend, fichiers de plus de 600 lignes, blocs de 8 lignes identiques (normalisées)
présents à plusieurs endroits. Un commit par point, pour pouvoir en refuser un à la revue.

### 5.1 Code mort

Pour vérifier de nouveau: chercher chaque `pub fn` nommée nulle part ailleurs que dans sa
définition, puis `cargo clippy` pour les fonctions privées devenues mortes en cascade.

TODO gardé volontairement: les coordonnées d'OSM et du rôle foncier pour les liens de recherche
quand le RQA n'en a pas (`display_street`, `street_validation/utils/display.rs`).

À retirer ou à lire: les liens des adresses OSM aux sections des rues scindées (`LinkSource::Osm`,
`source_links.rs`) sont enregistrés par `link_sources`, mais lus nulle part. Ils désignent en plus
l'adresse par son id dans la table des adresses OSM, que chaque téléchargement OSM remplace.

### 5.2 Doublons gardés volontairement

`combine_data_manager::clear_all_street_statuses` est la couche CLI (message affiché) de la requête du
même nom, comme les autres `save_*`; les deux `get_full_reported_table` désignent des tables
distinctes (`quebec_odonyms` et `rqrr`).

### 5.3 Performances

- Carte (`get_matched_addresses_geojson`), vue de Montréal au zoom 12 (21 territoires, 671 130
  points): 54 s en build de débogage (`cargo run --bin api-server`), 26,5 s en `--release`. Pistes
  restantes: la requête principale des unités du rôle foncier (5,7 s) et la boucle d'appariement.
- `get_address_counts_by_key`: 2,4 s par clic pour Montréal en build de débogage (20 ms pour une
  petite municipalité): `count_by_key` et `get_pr_names_by_key` analysent (`parse_street`) toutes
  les rues de la municipalité à chaque appel.
- Méthode de profilage: durées par étape (`eprintln!` temporaires), `sample <pid>` (macOS) pour le
  Rust, `pg_stat_activity` et `EXPLAIN ANALYZE` pour PostgreSQL. Pièges trouvés: `= ANY($n)` sur un
  grand tableau (lu en entier pour chaque ligne une fois le plan générique), `&&` entre grands
  tableaux, `parse_street` appelé pour chaque adresse au lieu de chaque nom distinct.
