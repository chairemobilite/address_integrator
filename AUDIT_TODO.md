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
  municipalités dont Montréal 44 478; importé comme NULL depuis `e763268`)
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

---

## 6. Audit global de novembre 2026

### 6.1 Important

- Pas de CI et `Cargo.lock` ignoré: clippy, tests et format reposent sur la discipline, et les
  binaires ne sont pas reproductibles.
- Requêtes sans délai d'expiration: `request()` dans `frontend/src/socket.ts` utilise `emitWithAck`
  sans timeout, donc la promesse reste en attente si le serveur tombe.
- Session perdue à la reconnexion: la session de validation est liée au socket et le frontend n'a
  aucun gestionnaire de reconnexion. Après un redémarrage d'`api-server`, les actions devraient
  échouer avec « No street validation started » (déduit du code, non reproduit).
- Hooks React non vérifiés: `eslint-plugin-react-hooks` est absent, donc les 41 `useEffect` n'ont
  pas de contrôle `exhaustive-deps`.
- Logique métier sous `cli/`: `api/street_validation.rs` et `db/openstreetmap/addresses_replace.rs`
  importent depuis `cli::`, dont des `save_*` qui écrivent dans le terminal.
- Pool de connexions (`db/mod.rs`):
    - en `TEST_MODE`, chacun des 145 appels à `get_shared_pool` crée un pool neuf;
    - le mot de passe n'est pas encodé dans l'URL de connexion;
    - deux tests relisent une variable qu'ils viennent d'écrire, un troisième n'a aucune assertion
      et exige une base dans les tests « unitaires ».

### 6.2 Hygiène

- Dépendances apparemment inutilisées (par grep, `cargo machete` n'est pas installé): `hex`, `wkb`,
  `geo-postgis`, `console`, `tower-http`, `testcontainers`, `tokio-test` dans backend, `uuid` dans
  shared. `tempfile` est déclaré deux fois.
- Fichiers suivis par git qui ne devraient pas l'être:
    - `rust/renamed.csv`, contre la règle d'`AGENTS.md`;
    - `rust/backend/tmp/66023_*.csv`;
    - `old/`, du JS de mars 2025;
    - `backups/ODA_QC_v1.zip`, 37 Mo;
    - `references/litterature/`: sept documents dont les droits de redistribution restent à
      vérifier (deux thèses, trois communications de conférence, un article de l'IJEECS et un
      document de travail de la Banque du Canada); ce qui n'est pas à distribuer va dans
      `references/not_distributed/`, ignoré par git.
- `.env.example`: `PORT`, `LOCALE` et `DB_COMBINED_TABLE_STREETS_IGNORED`, `_ERRORED` et
  `_WITH_MISSING_DISCRIMINATOR` ne sont lus nulle part.
- Variables manquantes: Rust prend une valeur par défaut là où les migrations lèvent une erreur.
- Postes Canada: un `reqwest::Client` neuf à chaque appel, sans timeout
  (`utils/canada_post/mod.rs`).
- Chaînes en français codées en dur, dans l'UI et dans le Rust (`ABORTED_MESSAGE`, messages de
  progression): une décision à prendre plutôt qu'un bogue.
- Modules non-React dans `frontend/src/components/`: une vingtaine de fichiers `.ts`.
- Migrations modifiées après leur commit de création: `2026_009` (OSM) et `2026_017` (combined).
- `yarn format:check` échoue localement à cause de `.claude/launch.json`, non suivi.

### 6.3 Ce qui est sain

- Clippy sans avertissement, `cargo fmt`, `tsc`, ESLint et Prettier propres.
- Les tests unitaires Rust (backend et shared) et les 212 tests Vitest passent.
- Pas d'injection SQL: les valeurs sont liées, et les interpolations sont des noms de tables ou des
  constantes.
- Aucun `any` ni `innerHTML` dans le frontend.
- 53 `unwrap`/`expect` hors tests; ceux qui ont été lus portent sur des regex littérales ou des
  `Option` garanties.
- Les réponses périmées de la carte sont ignorées.

### 6.4 Non couvert

- Suite d'intégration complète non lancée.
- Pas d'audit de vulnérabilités des dépendances (`cargo audit` absent, `yarn npm audit` non lancé).
- Lecture intégrale de la couche API, du remplacement OSM, des décisions d'adresses, de la
  configuration et du pool. Le reste (CLI d'import, mappers, analyse des noms de rue, la plupart des
  composants React) est échantillonné.
- Performances non remesurées: la section 5.3 reste la référence.

---

## 7. Audit de maintenabilité de novembre 2026

Méthode, en plus de celle de la section 5: fonctions publiques et types partagés nommés seulement
dans des tests, fonctions de plus de 60 lignes des plus gros fichiers avec leur niveau
d'imbrication, et pour chaque changement de l'appariement, comparaison des réponses de
l'`api-server` avant et après (toutes les adresses de municipalités validées, leur rapport et
leurs adresses à valider).

### 7.1 Appariement des adresses

- `matched_features` (`db/combined/matched_addresses/mod.rs`) fait 964 lignes, avec 11 niveaux
  d'imbrication et 17 `await`: une seule boucle par municipalité, qui prépare ses index puis
  parcourt les adresses. Ses tests unitaires ne couvrent que `match_address` et
  `RangeSummary::add`.
- Les propriétés d'une adresse sont écrites avec `json!`, sans type: la macro a une limite de
  clés, donc des propriétés sont ajoutées après coup, et `to_validate.rs`,
  `municipality_report/addresses.rs` et `cli/osm_unit_lists.rs` les relisent par leur nom. Une
  struct sérialisée donnerait un contrat vérifié à la compilation, à reprendre dans le type
  `MatchedAddress` du frontend, écrit à la main.
- Ordre proposé: la struct des propriétés d'abord, puis le contexte d'une municipalité dans une
  struct et une fonction par adresse.
- À décider: les unités d'une adresse avec suffixe civique (796A) absentes d'OSM sont listées
  (`osm_unites_manquantes`) sans que son statut passe à `a_completer`, contrairement à une adresse
  sans suffixe (`units_missing` dans les deux appels de `compare_with_osm`).

### 7.2 Code sans appelant en production

- Fonctions appelées seulement par des tests d'intégration: `validate_address_string`,
  `process_addresses_file`, `fetch_osm_streets_by_municipality_code`, `get_municipality_by_id` et
  `get_validations_by_old_normalized_by_municipality`. Les retirer demande de réécrire ces tests.
- `UniqueAddress::new_with_postal` ne sert qu'à construire des données de test, dans deux
  fichiers.
- `rust/docs/rust-patterns-guide.md`: ses exemples utilisent `OsmId`, un type retiré.
- À vérifier: les validateurs en terminal (`street-validator`, `address-validator`) servent-ils
  encore depuis l'interface web? Sinon, leurs menus et leur affichage (`cli/street_validation`,
  `cli/address_validation`) sont le plus gros retrait possible, une fois déplacé ce que l'API en
  importe (section 6.1).

Gardés volontairement: les types exportés du frontend que seul leur fichier nomme (`UrlView`,
`BaseMapLayer`, etc.) sont dans la signature de fonctions exportées.

### 7.3 Tests

- Suite d'intégration: `ignored_addresses_integration_tests` et
  `osm_street_links_integration_tests` sont restés bloqués une fois chacun, sans activité ni
  requête en cours, pendant un lancement de toute la suite. Chacun passe seul, et les lancements
  suivants de la suite ont passé. Cause non trouvée.
- L'ordre des noms de `postal_city_names` n'a pas de test: sur la base de test, PostgreSQL trie
  les lignes sans `ORDER BY`.

### 7.4 Frontend

- `MatchedAddressAttributes` et `CombinedStreets` sont chacun un seul composant de plusieurs
  centaines de lignes, le second avec une dizaine d'états et autant de requêtes.
- `App.tsx` porte une vingtaine de `useState`.

### 7.5 Non couvert

- Pas relu: les CLI d'import, la validation des rues en terminal, les migrations Knex.
- Performances non remesurées.

---

## 8. Revue complète de décembre 2026

Méthode: lecture par zone (API et contrat des événements, actions de la validation des rues, actions de
la validation des adresses, carte et coquille de l'interface, appariement des adresses, reste de la
couche `db`, CLI et `shared`, migrations, scripts et docs), puis relecture du code derrière chaque
constat. Sans mention, un constat est confirmé par lecture du code seulement; « reproduit » veut dire
exécuté; « à vérifier » veut dire non relu une seconde fois, ou dépendant des données. Aucune requête
n'a été lancée sur la base: les fréquences réelles restent à mesurer.

Clippy, `cargo fmt`, les tests unitaires Rust, les tests Vitest, `tsc` et ESLint passent.

### 8.1 Validation des rues (interface)

- Plusieurs municipalités sélectionnées: le serveur garde une session par socket
  (`api/street_validation.rs`), l'interface affiche un `CombinedStreets` par municipalité (`App.tsx`)
  et `streetValidation.action`, `.street`, `.qoNames` et `.qoDiscriminators` n'envoient pas de code de
  municipalité. Une action du panneau de A s'applique à la session de B (« Unknown street », ou une
  écriture dans B pour un nom présent dans les deux), puis le sommaire de B remplace celui de A.
- Scission impossible à annuler: le bouton d'annulation n'est que dans la liste des différences
  (`CombinedStreets.tsx`), qui exclut les rues ayant une action manuelle, et une section en a toujours
  une (« User split in sections… », `get_manual_actions`).
- `apply_action` accepte toute action dans tout état: une rue peut être confirmée dans la liste
  pendant que son formulaire de scission est ouvert, puis scindée, et ses tronçons appartiennent alors
  aux deux.
- Une rue incomplète ayant une différence ignorée ou signalée (une action manuelle) quitte la liste des
  différences: la municipalité peut s'afficher comme complète sans l'être.
- Confirmer et ignorer n'ont pas d'annulation dans l'interface (`remove_ignore_status` existe pour le
  terminal seulement).
- `summary.osm_mismatched` n'est lu qu'au chargement de la session: une différence ignorée ou signalée
  reste dans la liste jusqu'à une nouvelle validation.
- `refresh_completeness` tourne trois fois par action (dans `apply_action`, puis deux chargements de
  la liste par `updateSummary`), sans transaction, et peut tourner en parallèle avec lui-même.
- `QoReportDialog`: la note d'un signalement annulé est proposée, puis enregistrée, pour l'odonyme
  suivant.
- `StreetList` garde un seul identifiant en attente, et les boutons d'enregistrement de
  `StreetDifferenceActions` et de `QoReportDialog` ne sont jamais désactivés.
- Un groupe de rues est enregistré par une requête par rue (`Promise.all`): un échec partiel laisse le
  groupe à moitié enregistré.
- La réinitialisation n'appelle pas `onCombinedChange`: la carte garde l'état précédent.
- À vérifier: une section nommée comme une rue combinée existante la prend (`split`, upsert par nom
  normalisé); une rue déjà remplacée reste proposée comme cible d'un lien (`to_match_with`).

### 8.2 Validation des adresses (interface)

- `isSameAddress` (`samePointAddresses.ts`) compare `id_provinc`, `numero`, `etiquette` et `combinee`:
  deux adresses RQA sans unité du rôle foncier, de même numéro sur deux rues, sont la même. Après un
  rechargement de la vue, l'adresse ouverte reçoit les propriétés de l'autre, et la décision suivante
  peut porter sur elle. À ajouter aux clés: `identifiant_unique_adresse` et `odonyme`.
- `AddressDecisionMenu.select('')` choisit `undoDecision` (ligne supprimée) ou `undoAction` selon les
  drapeaux connus de ce menu: un signalement fait dans un autre menu de l'adresse est perdu. Toujours
  appeler `addresses.undoAction` corrige et simplifie.
- `MatchedAddressAttributes` n'a pas de `key`: « toutes les unités » et une raison non enregistrée
  restent d'une adresse à la suivante.
- Une seule colonne `action`: `accept_osm_but_update_pr` remplace `accept_out_of_sequence`,
  `accept_rqa` ou `accept_rqa_street`, et l'adresse n'est plus combinée au rechargement.
- Annuler `keep` laisse le signalement que `keep` avait ajouté: l'adresse n'est plus à valider, et
  `RangeCandidates` annule la même décision avec `undoDecision`.
- « Toutes les unités » avec « ignorer » envoie N `ignore_address` en parallèle sur la même clé, chacun
  sans transaction, alors qu'une adresse ignorée couvre déjà le numéro civique.
- La raison d'une décision n'est jamais effacée (`COALESCE(EXCLUDED.reason, t.reason)`,
  `clear_address_action`): une ancienne raison suit une nouvelle action et sort dans les exports. La
  raison de `force_osm` partage la même colonne.
- Déplacer le point d'une adresse RQA ignorée l'affiche combinée, mais elle reste ignorée
  (`move_rqa_address` n'appelle pas `unignore_address`).
- « Suivante » rouvre des adresses déjà décidées une fois la liste parcourue, et « Suivante dans la
  municipalité » reste sur une adresse combinée à corriger dans OSM, qui ne peut pas être décidée.
- Une adresse ignorée et signalée est exportée avec `decision: null`, sans sa raison.
- `addr:flats` n'est pas comparé à `MAX_TAG_LENGTH` (`osmNodesToAdd.ts`): plus de 255 caractères vers
  70 unités.
- `rqaId` (`MatchedAddressAttributes.tsx`) est la première ligne RQA du numéro civique, sans filtre
  sur l'unité ni le suffixe, dans un ordre non défini.
- Toute décision sur une unité annule l'ignoré de tout le numéro civique (`decide_address`).
- À vérifier: `onDecision` applique sa réponse à l'adresse ouverte à l'arrivée de l'accusé, pas à celle
  de la décision.

### 8.3 Carte et coquille de l'interface

- `request()` (`socket.ts`) rejette quand le serveur est injoignable, mais socket.io garde le paquet
  et l'envoie à la reconnexion: l'action refusée s'exécute, et deux fois si l'utilisateur a recommencé.
  Le point « requêtes sans délai d'expiration » de la section 6.1 est en partie dépassé: la promesse
  est rejetée à la déconnexion.
- La vue de l'URL est perdue au rechargement avec deux municipalités sauvegardées ou plus
  (`keepUrlView` ne couvre que le premier contour, `MunicipalityMap.tsx`).
- Le contour d'une municipalité retirée revient quand sa réponse arrive après le retrait (`App.tsx`).
- Rien n'est réinitialisé au retrait d'une municipalité: rue ou adresse sélectionnée, sections,
  rapport ouvert, date du téléchargement OSM.
- `error` n'est effacé que par trois actions: l'erreur d'un téléchargement OSM reste après la reprise
  réussie.
- Un clic sans majuscule sur un point non validable désélectionne le tronçon RQRR, mais pas une rue
  OSM (`onMatchedAddressClick(undefined)`).
- « Sélectionner sur la carte » est désactivé après un rechargement à un zoom élevé (`zoom` commence à
  0 dans `App`).
- Un téléchargement OSM ne rafraîchit ni `OsmStreetAttributes`, ni `AddressCounts`, ni
  `CombinedStreets`, ni un rapport ouvert.
- `MunicipalitiesInView`: `lastRequest` est incrémenté après le test du zoom, donc une réponse tardive
  redessine les municipalités sous le zoom minimal.
- `nodesCopied` et `correctionsCopied` n'ont pas de forme au singulier.
- `JSON.parse` des municipalités sauvegardées sans garde: une valeur corrompue empêche le chargement.

### 8.4 API

- Un chargement de session en arrière-plan qui échoue n'est que journalisé (`saved_summary`): les
  actions suivantes répondent « No street validation started », sans la cause.
- `osm.replace` et `osm.replaceAddresses`: un échec à la municipalité k perd le résultat des
  précédentes, déjà remplacées en base, et la carte n'est pas rafraîchie.
- `addresses.matched` n'annule pas le calcul précédent: chaque déplacement de la carte en lance un
  nouveau pendant que les autres finissent (la section 5.3 donne leur durée). Le `RunningTask` de la
  validation des rues peut servir.
- `combinedStreets.reset` n'annule pas un `start` en cours, qui réenregistre ensuite ses résultats.
- À vérifier: `track` remplace la poignée d'annulation d'une tâche de la même municipalité, donc un
  `start` peut finir après le choix d'une autre municipalité et remplacer sa session.

### 8.5 Appariement des adresses

- `pr_keys` (`matched_addresses/pr.rs`) lit les liens du rôle foncier par nom de rue, sans filtre de
  municipalité: une rue scindée dans A peut rendre douteuses les adresses de même nom dans B. La
  recherche du lien est aussi linéaire pour chaque adresse.
- `delete_ignored` (`ignored.rs`) supprime les adresses ignorées de même clé sans discriminant: ignorer
  le 106 d'une section supprime l'ignoré du 106 d'une autre. `ignore_address` supprime puis insère
  sans transaction.
- Une adresse ignorée dont une source a changé, et qui serait combinée, sort comme combinée, sans
  `a_revalider` ni sa raison (`mod.rs`), contrairement à la méthodologie.
- Les décisions RQA sont lues par des sous-requêtes scalaires sur `source_id` seul (`rqa.rs`), alors
  que la clé de la table inclut le numéro civique et le nom de rue: deux lignes pour un identifiant
  font échouer `addresses.matched` pour la municipalité.
- `seen` garde une seule ligne du rôle foncier par numéro civique, dans un ordre non défini: les unités
  lettrées des autres lignes sont perdues (`mod.rs`, `missing_rqa_units.rs`). À vérifier en base.
- Les adresses RQA avec suffixe et les unités horizontales sont émises une fois par unité du rôle
  foncier combinée au numéro civique, sans dédoublonnage.
- `get_missing_units_features` ignore les sections retournées par `pr_keys`: l'export peut placer une
  unité manquante sur une autre section que la carte.
- Les décisions sont indexées par (unité, numéro, rue): une décision sur 226A vaut pour 226B à 226D.
- `CivicRange::civics()` avance de 2: une plage de parité mixte perd sa fin (10 dans « 7 à 10 »), sans
  avertissement.
- `kept_addresses_features` (`db/rqa/reports.rs`) exporte toute décision `keep` signalée sans revérifier
  que le RQA n'a toujours pas l'adresse.
- Performances: les empreintes de toutes les adresses ignorées sont recalculées à chaque requête de la
  carte, et `get_pr_names_by_key` tourne jusqu'à trois fois par municipalité.
- À vérifier: deux graphies RQA de même clé (`names_by_key`); `units_of_other_unit` avec deux unités
  lettrées au même numéro; `MIN_NEIGHBOURS` compte des lignes plutôt que des numéros civiques; un
  `addr:housenumber` de 10 chiffres ou plus fait échouer `get_related_addresses`.

### 8.6 Couche `db`

- `fetch_overpass` ne lit pas le champ `remark`: une réponse HTTP 200 après un dépassement de délai ou
  de mémoire vide la municipalité (rues, adresses, bâtiments) et enregistre une liste vide ou
  partielle.
- Téléchargement OSM dans la vue: les lieux, les bâtiments et les adresses sont supprimés par
  `ST_Intersects` avec la vue, alors que l'API OSM ne retourne que les éléments ayant un nœud dans la
  vue. Un grand polygone est supprimé sans être retéléchargé. Les rues le font correctement.
- `compute_links` (`source_links.rs`) ne supprime jamais un lien automatique devenu douteux, et aucun
  code n'écrit `method = 'manual'`.
- `CombinedStreets::load` (`combination_errors.rs`) appelle `get_address_counts_by_key` pour chaque
  rue ignorée.
- `fetch_place_relations` télécharge chaque relation de lieu de la vue, sans limite ni reprise.
- `= ANY($n)` sur de grands tableaux, contre la convention d'`AGENTS.md`: `streets_crud.rs`,
  `rqrr/osm_mismatches.rs`, `openstreetmap/streets_import.rs`, `matched_addresses/mod.rs`.
- Un tronçon de frontière ignoré ou signalé est enregistré sous la municipalité de gauche: celle de
  droite ne le voit pas.
- `COALESCE(official_name, name)` dans certains fichiers, `COALESCE(NULLIF(official_name, ''), name)`
  dans d'autres.
- À vérifier: `is_excluded_sql` donne NULL pour un `classification_routiere` NULL, donc le tronçon
  disparaît des requêtes en `NOT`; `upsert_combined` remplace les booléens d'état.
- Dans du code qui ne servait qu'aux validateurs en terminal, retirés depuis (`ignoreAll` reste accepté par
  `streetValidation.action`, sans appelant dans l'interface):
    - `upsert_street_ignored_globally` met `municipality_code` à NULL pour ce nom dans toute la
      province;
    - `cleanup_obsolete_osm_validations` ne teste pas `is_in_rqrr` et supprime des rues présentes au
      RQRR;
    - `save_validated_addresses` continue sur une transaction en échec, puis annonce des adresses
      enregistrées qui ne le sont pas;
    - le cache de Postes Canada garde les échecs 30 jours, et son `INSERT` sans `ON CONFLICT` échoue
      une fois l'entrée expirée.

### 8.7 Noms de rue, CLI et imports

- Reproduit avec `parse-street`:
    - « Rue du Nord »: spécifique `du`, orientation `Nord`; de même « Chemin du 10e »;
    - « Rue St.-Jean » devient « Rue Saint--Jean »;
    - « Boulevard Dagenais O (Fabreville) » garde `o` dans sa clé normalisée;
    - « Rue E » est corrigé en « Rue Est ».
- `data_fetcher.rs`, utilisé par la session de l'interface: l'erreur de lecture d'une source est
  affichée et la source est retirée, donc toutes les rues deviennent « absentes d'une source requise »;
  deux noms d'une source de même clé s'écrasent.
- Imports qui vident avant de valider: `import_rqa` (`TRUNCATE … CASCADE` avant `ogr2ogr`),
  `import_quebec_odonyms`, `import_dgeq`, `import_osm`. `import_quebec_toponyms` est le modèle à suivre.
- `import_stat_can_oda`: une coordonnée illisible devient 0, donc un point à (0, 0), et un champ vide
  devient `''` plutôt que NULL.
- `import_dgeq`: `DISABLE TRIGGER ALL` à chaque lot désactive aussi les clés étrangères.
- `overpass_queries.rs`: `[timeout:90]` fixe, donc `--timeout` ne change que le délai du client HTTP.
- `normalize_latin_text` fait une soixantaine de `replace` par appel, sur le chemin lent de la section
  5.3.
- À vérifier: `format_postal_code` découpe par octets; `survey_address_matcher` indexe les
  municipalités par nom seul.

### 8.8 Migrations, scripts et configuration

- En `TEST_MODE`, `get_env_value` retombe sur `DB_NAME` quand `TEST_DB_NAME` manque
  (`shared/src/config/mod.rs`), ce que `knexConfig.ts` ne fait pas: sans `TEST_DB_NAME`, les tests
  d'intégration écrivent dans la base de production.
- Les vues matérialisées des noms de rue du DGEQ et d'ODA ne sont rafraîchies par aucun import.
- Les scripts `psql` (`importRqrr.sh`, `importBoundaries.sh`, `importDistricts.sh`, ceux du rôle
  foncier) ignorent `TEST_MODE` et utilisent toujours `DB_NAME`.
- `remote.sh` passe le mot de passe distant sur la ligne de commande de `psql`, comme `import_rqa`
  dans l'argument `PG:`.
- La procédure de restauration du README lance `replace:propertyRegistry` avant que la table des
  municipalités existe.
- Le `down` de `2025_004` (rôle foncier) supprime des tables que son `up` n'a pas créées.
- Index en double créés par les migrations: `increments().unique().primary()`, et `unique()` avec
  `index()` sur la même colonne.
- `yarn migrate` ne compile pas: une nouvelle migration `.ts` n'est pas appliquée avant
  `yarn compile`.
- `backend/package.json`: `build` désigne un `tsconfig.build.json` absent; `knex-postgis`, `ts-node` et
  `ts-node-dev` ne sont pas importés.
- `API_PORT` manque dans `.env.example`, et le proxy de Vite ne lit pas `.env`.

### 8.9 Code mort

- Interface: `ReportToMinistry.tsx`; les neuf `frontend/src/images/poi_*.png`; `setAnimationEnabled`,
  `disableAnimation` et `arrowSpacing` d'`AnimatedArrowPathLayer`; `@vitest/coverage-v8`.
- Événements sans appelant: `addresses.doubtful`, `addresses.related` (et `doubtful_addresses.rs`),
  `streetValidation.search`; les variantes `Future`, `Edit`, `IgnoreAll`, `IgnoreBoundary`, `Error` et
  `MissingDiscriminator` de `StreetAction`, et `viaSearch`, toujours `false`. `TODO.md` prévoit
  d'ajouter `edit`, `future`, `error` et `ignoreAll` à l'interface.
- `Postpone` et `postponed` n'ont pas d'effet dans l'interface: « passer » fait un aller-retour pour
  rien.
- Rust: les 11 constantes `ACTION_*` et `DATA_SOURCE_ABBREVIATIONS` (`street_validation/models.rs`),
  `utils/data_aggregation.rs` (vide), `CANADA_POST_STREET_GENERIC_EXPANSIONS`,
  `RetrieveAddressResponse`, `format_municipality_code`, et dans `db/dgeq/queries.rs`
  `search_municipalities` et `get_municipality_by_code`.
- Base: les tables `regions` et `communautes_metropolitaines`, les vues `combined_streets_final` et
  `dgeq_addresses_formatted`.

### 8.10 Simplifications

- `ack.send(&Status::from(…)).ok()` est répété 69 fois dans `api/`, et la lecture d'un GeoJSON
  (`serde_json::from_str(…).context(…)`) une dizaine de fois.
- `parse_street` retourne un `Result` sans chemin d'erreur: chaque appelant porte une gestion inutile.
- Six blocs `request('streetValidation.action', …)` presque identiques dans `CombinedStreets.tsx`.
- Trois fonctions « supprimer la ligne s'il ne reste rien, sinon la modifier » dans
  `address_decisions.rs`, et trois `remove_*_status` dans `street_status_queries.rs`.
- La même clé `decisions.get(…)` est reconstruite sept fois dans `matched_features`.
- Tests d'intégration: `refresh_street_names` est copié dans 13 fichiers et `cleanup` défini dans 27.

### 8.11 Docs et tests

- `README.md`: `yarn migrate:status` et `yarn migrate:rollback` n'existent pas; le binaire est
  `import-statcan-oda`; `--` manque dans l'exemple de `street-validator` (aussi dans
  `project-rule.mdc` et `street_validator_README.md`); « Foreign key relationships » est contredit par
  `2026_014_dropSourceForeignKeys`.
- `quebecMunicipalities/README.md` annonce une suppression en cascade, alors que les clés sont en
  `RESTRICT`.
- `import_osm_README.md`: `--yes` manque, et `--truncate` est décrit sans `--municipality-code`.
- `canada_post_integration_test.rs` n'a pas `skip_if_no_integration_tests!`: `yarn test` appelle l'API
  de Postes Canada.
- `skip_if_no_integration_tests!` retourne sans rien faire: les tests désactivés sont comptés `ok`,
  pas `ignored`.
- `test_parse_street_name` passe tous les cas du YAML dans une boucle: le premier échec cache les
  autres.

### 8.12 Non couvert

- Aucune requête sur la base: les constats « à vérifier » et toutes les fréquences.
- Rien n'a été essayé dans le navigateur: les scénarios de l'interface sont déduits du code.
- Pas relus: les menus des validateurs en terminal (`cli/street_validation/actions`, `input`,
  `export`), la plupart de `shared/src/types`, les corps des tests, la comparaison colonne par colonne
  des tables des sources avec leurs structs Rust.
- Validateurs en terminal retirés (question de la section 7.2). Restent sans appelant, à garder ou à
  retirer: le client de Postes Canada et son cache (`utils/canada_post`,
  `cli/address_validation/canada_post_formatting.rs`, `canada_post_cache_queries.rs`), l'enregistrement
  des adresses combinées (`combined_addresses_queries.rs`, `address_queries.rs`, les types de
  `shared/src/types/address_validation.rs`), `osm_sync_queries.rs`, et la dépendance `crossterm`.
