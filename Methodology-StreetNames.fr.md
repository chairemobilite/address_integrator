# Méthodologie de validation des odonymes (noms de rues)

[English version](Methodology-StreetNames.md)

Ce document décrit comment les odonymes d'une municipalité québécoise sont décomposés et
normalisés, validés entre les sources, corrigés dans OpenStreetMap (OSM) et enregistrés dans
`combined_streets`. Les adresses sont validées ensuite, avec leur propre méthodologie
([Methodology-Addresses.fr.md](Methodology-Addresses.fr.md)).

Un **odonyme** est le nom d'une voie de communication (rue, avenue, rang, montée, ruelle, route,
autoroute, etc.); « nom de rue » en est le synonyme courant. Le code utilise le terme anglais _street_.

## Objectif et principes

- **Base finale**: les ways OSM portent les odonymes et les tags complets et corrects.
  `combined_streets` est le registre de tous les odonymes validés de chaque municipalité, lié aux
  clés de chaque source.
- **Clé d'appariement**: l'odonyme normalisé (voir plus bas) relie toutes les sources. Il
  ne peut pas être stocké dans OSM, donc `combined_streets` conserve le lien vers les ways OSM dans
  une table de jointure.
- **Travail manuel seulement là où c'est nécessaire**: tout ce qui peut être détecté
  automatiquement l'est; l'utilisateur ne tranche que les cas ambigus, dans l'interface web. Une rue
  dont l'odonyme normalisé est dans le RQRR, le rôle foncier et OSM (correspondance parfaite) est
  ajoutée automatiquement à `combined_streets` (`REQUIRED_SOURCES`), sauf si un de ses segments
  RQRR ou une de ses rues OSM diffère de l'autre source (discriminant manquant, extrémités trop
  éloignées) sans être corrigé ou ignoré, ou si l'utilisateur doit d'abord la vérifier: segments RQRR
  de ce nom en plusieurs parties à plus de 100 m les unes des autres (`SPLIT_STREET_DISTANCE_METERS`,
  p. ex. deux rues d'anciennes municipalités sans discriminant), ou discriminant RQRR alors qu'une
  source a le nom sans discriminant; sa présence dans les autres
  sources (Odonymie Québec, DGEQ, RQA) est enregistrée, mais pas requise. Le DGEQ sert seulement à
  trouver des adresses manquantes, et l'ODA n'est pas utilisée, car encore incomplète au Québec.
- **Traçabilité**: chaque décision est conservée (table de validation) afin que la méthode et ses
  résultats puissent être décrits et reproduits dans un article scientifique.

## Composantes et normalisation des odonymes

### Composantes d'un odonyme

Les odonymes du Québec sont décomposés en plusieurs composantes afin de pouvoir les normaliser et les comparer:

- **Générique**: le type de voie (p. ex. « Rue », « Avenue », « Boulevard », « Chemin »)
- **Spécifique**: la partie distinctive du nom (p. ex. « Pins » pour « Rue des Pins », « Laurier », « Saint-Laurent »). Certains y incluent la particule, mais pas nous.
- **Particule (déterminant)**: les articles ou prépositions qui peuvent précéder la partie spécifique (p. ex. « de la », « du », « des »), appelés « particule » (ou « particule de liaison ») dans le guide des noms de rues et d'adressage du gouvernement du Québec
- **Orientation**: les indicateurs de direction, habituellement à la fin (p. ex. « Nord », « Sud », « Est », « Ouest », « Nord-Ouest »…), aussi appelés direction
- **Discriminant**: qualificatif additionnel, entre parenthèses, pour distinguer des rues semblables dans une même municipalité
- **Numéro**: pour les rues numérotées (p. ex. « 1 » dans « 1re Avenue », « 100 » dans « 100e Rue »)
- **Suffixe du numéro**: le suffixe qui suit le numéro (p. ex. « e » dans « 100e », « re » dans « 1re »)

### Exemples

1. « Boulevard Saint-Laurent Nord »
    - Générique: « Boulevard »
    - Spécifique: « Saint-Laurent »
    - Particule: aucune
    - Orientation: « Nord »
    - Numéro: aucun
    - Suffixe du numéro: aucun

2. « Rue de la Montagne »
    - Générique: « Rue »
    - Spécifique: « Montagne »
    - Particule: « de la »
    - Orientation: aucune
    - Numéro: aucun
    - Suffixe du numéro: aucun

3. « 100e Avenue Ouest »
    - Générique: « Avenue »
    - Spécifique: aucun
    - Particule: aucune
    - Orientation: « Ouest »
    - Numéro: 100
    - Suffixe du numéro: « e »

4. « Route 132 »
    - Générique: « Route »
    - Spécifique: « 132 »
    - Particule: aucune
    - Orientation: aucune
    - Numéro: aucun (note: « 132 » est traité comme spécifique, et non comme numéro)
    - Suffixe du numéro: aucun

### Cas particuliers

- **Rues numérotées**: les rues comme « 1re Avenue » ou « 100e Rue » sont décomposées avec le numéro et le suffixe séparés du générique.
- **Routes et autoroutes**: les routes comme « Route 132 » ou « Autoroute 20 » gardent le numéro dans le spécifique.
- **Particules suivies d'un nombre**: dans des cas comme « Rang des 21 », le nombre reste dans le spécifique lorsqu'il est précédé d'une particule.

### Processus de normalisation

Chaque composante de l'odonyme est normalisée:

- **Corrigé**: retrait des abréviations, comme « st/ste » → « saint/e » et « ième » → « e »
- **Normalisé**: mise en minuscules, retrait des accents, uniformisation des espaces et de la ponctuation
- **Normalisation par composante**: chaque composante (générique, spécifique, particule, orientation, discriminant) a sa propre version normalisée

## Système de validation des rues

L'interface de validation (web) sert à valider et consolider les odonymes de plusieurs sources:

### Actions de validation

L'utilisateur peut choisir parmi les actions suivantes pour résoudre les divergences d'odonymes:

- **Confirmer**: conserver le nom tel quel, comme entrée distincte
- **Remplacer**: remplacer par un nom semblable trouvé dans d'autres sources; la rue combinée de ce nom est
  alors aussi dans les sources du nom remplacé (p. ex. dans le RQRR quand seul le nom remplacé y est)
- **Ajouter un alternatif**: ajouter comme nom alternatif d'une rue existante. Comme pour un remplacement,
  la rue est l'un des noms semblables proposés, ou toute autre rue non ignorée de la municipalité, cherchée
  par son nom
- **Corriger le nom**: saisir le bon nom, quand aucune autre source ne l'a; la rue est combinée avec ce nom. Le
  nom d'une autre rue combinée est refusé: remplacer plutôt la rue par elle
- **Mettre en erreur**: écarter une rue dont le nom est à corriger dans sa source, avec la raison, listée avec elle
- **Ignorer**: ignorer l'odonyme dans cette municipalité seulement
- **Scinder**: donner un discriminant à chaque partie d'une rue en plusieurs parties dans la municipalité
  (voir Segments et sections)
- **Rattacher**: donner les segments RQRR d'une rue dont le discriminant est erroné dans le RQRR à la rue
  OSM qu'ils longent, dont l'`official_name` a le bon (voir Segments et sections). Les segments d'une section
  dont le discriminant saisi à la scission est erroné la quittent pour une section nommée comme dans OSM; une
  section laissée sans segment est supprimée
- **Reporter**: laisser une rue en plusieurs parties à vérifier plus tard

Une confirmation, un remplacement, un nom alternatif, une correction, une mise en erreur, une scission et un
rattachement peuvent être annulés: la rue est alors à vérifier de nouveau. Annuler une confirmation supprime la
rue combinée, avec ses adresses combinées, sauf si une autre rue est remplacée par elle. Annuler un remplacement ou
une correction retire de la rue de l'autre nom les sources qu'elle avait seulement par le nom annulé, ou supprime
cette rue si plus rien ne la garde.

### Enregistrements des rues combinées

Le système conserve des enregistrements de rues combinées qui comprennent:

- **Information sur les sources**: quelles sources contiennent chaque odonyme
- **Noms propres à chaque source**: les noms originaux de chaque source sont conservés
- **Composantes décomposées**: toutes les composantes normalisées, pour la comparaison
- **Historique de validation**: toutes les décisions de validation prises
- **Noms alternatifs**: noms alternatifs OSM et alternatifs définis par l'utilisateur

À chaque validation, et après chaque téléchargement OSM ou décision sur une différence, une rue déjà combinée
reçoit les sources où son nom se trouve et qui lui manquaient, ex. OSM une fois son `official_name` ajouté.
Sauf à l'annulation d'un remplacement ou d'une correction, une source n'est jamais retirée d'une rue combinée.
Les sections d'une rue scindée gardent les sources qui leur sont liées.

Pour qu'aucune rue ne soit perdue entre les sources et les rues combinées, le rapport d'une municipalité
compte ses segments RQRR et ses rues OSM par état, chacun dans un seul état: exclu (sans nom, pas une rue,
terminé), signalé comme inexistant, combiné sans erreur, à corriger, ou laissé sans rue combinée ni erreur
(rue ignorée, rue en attente de ses différences RQRR / OSM, reporté, nom d'une autre rue, toponyme, signalée
manquante au RQRR). Les noms de ceux laissés de côté sont listés, pour revoir les décisions qui les
concernent. Un segment ou une rue OSM dans aucun de ces états est listé à part: c'est une erreur du code,
pas des données.

### Segments et sections

- **Segment**: un segment routier du RQRR, soit une ligne de la table `road_segments`, avec un odonyme de
  chaque côté.
- **Section**: une des parties d'un odonyme présent plusieurs fois dans une municipalité, soit tous les
  segments routiers ayant le même discriminant, ex. `Chemin des Buttes (Havre-Aubert)` et
  `Chemin des Buttes (Havre-aux-Maisons)` aux Îles-de-la-Madeleine (1023). Chaque section a son propre
  enregistrement de rue combinée. Ses segments sont ceux qui portent son nom RQRR quand le RQRR a le
  discriminant; quand le discriminant a été saisi à la main pour être proposé au RQRR (rue scindée dans
  l'interface), ils sont listés dans `rqrr_segment_ids`. Il en va de même des segments au discriminant
  erroné dans le RQRR rattachés à une rue OSM (ex. des segments de `Boulevard Dagenais (Fabreville) Ouest`
  situés dans Vimont, à Laval (65005), rattachés à `Boulevard Dagenais Ouest (Vimont)`): ceux qui sont en
  entier à moins de 20 m des voies OSM de cet `official_name`. La rue d'où ils viennent garde ses autres
  segments.

## Sources et leur rôle

| Source                        | Rôle pour les odonymes                                                                   |
| ----------------------------- | ---------------------------------------------------------------------------------------- |
| RQRR (réseau routier du MTMD) | Nom officiel de chaque segment routier, par côté, avec la géométrie                      |
| Odonymie Québec (CTQ)         | Odonymes officialisés et désofficialisés, numéros de route (`mtq_number`)                |
| Toponymie Québec (CTQ)        | Noms des anciennes municipalités, orthographe des discriminants à proposer               |
| OSM                           | Noms actuels sur la carte, noms non officiels, géométrie; corrigé ici                    |
| Rôle foncier, DGEQ, ODA, RQA  | Noms utilisés dans les adresses, pour trouver les odonymes absents des sources routières |
| Limites municipales (MRNF)    | Limites officielles `admin_level=8`, utilisées pour vérifier le découpage des ways       |

**Segments RQRR sans nom.** Le RQRR nomme `Voie` les chemins privés et les bretelles d'échangeurs
autoroutiers, sans partie spécifique (17 773 segments dans 625 municipalités en 2026). Les segments
nommés `Voie` des deux côtés restent dans la table RQRR, mais sont exclus de la carte et de toute
analyse (`RQRR_UNNAMED_ODONYMS` dans `rust/shared/src/config/rqrr.rs`); un segment ayant un vrai nom d'un
côté est conservé. Les noms génériques plus rares (`Chemin Privé`, `Rue Privée`, `Rue Sans Nom`,
etc., de 2 à 39 segments chacun) peuvent être de vrais noms et sont vérifiés au cas par cas. Odonymie
Québec n'a aucun nom de ce type: tous ses odonymes officiels et désofficialisés de 2026 ont une
partie spécifique, `Voie` seul n'est jamais officiel, et les noms contenant `Sans Nom`, `Privé` ou
`Voie` sont de vrais noms (`Lac-Sans-Nom, Chemin du`, `Privé, Chemin des` à Sainte-Hedwidge,
`Voie, Rue de la` à Lévis).

**Liaisons maritimes RQRR.** Les 99 segments classés `Liaison maritime` (`classification_routiere`) ne
sont pas des rues: comme les segments sans nom, ils restent dans la table RQRR, mais sont exclus de la
carte et de toute analyse (`RQRR_EXCLUDED_CLASSIFICATIONS` dans `rust/shared/src/config/rqrr.rs`).

**Lieux du RQRR.** Les segments RQRR dont la `caracteristique_route` est `Virtuel` (1 742 dans 313
municipalités en 2026, d'environ 5 m) n'ont pas de route: ils ancrent les adresses d'un lieu (une île, un
lac, un club, un canton…) ou d'une rue sans route. Un côté dont le nom n'a pas de générique de rue nomme
un lieu (ex. `Île Morton`, `Lac à Jules`; `Chemin Adam` reste une rue; `RQRR_VIRTUAL_CHARACTERISTIC` dans
`rust/shared/src/config/rqrr.rs`). Un lieu ne demande aucune rue OSM et on n'en crée pas dans OSM: il
concorde quand un lieu OSM du même nom (`name` ou `official_name`, avec un tag `place`, `natural`,
`water`, `waterway`, `leisure` ou `tourism`) est dans la tolérance, ex. l'île `place=islet` qui le
contient, et diffère sinon. Ce lieu OSM est la source OSM du nom; le rôle foncier n'est pas requis pour
un lieu, mais il est noté quand il a le nom. Les lieux OSM ne sont téléchargés qu'avec les données OSM des limites de la
carte, une municipalité entière en ayant trop; les adresses d'un lieu l'utiliseront comme `addr:place`.

**Corrections du RQRR signalées au ministère.** Un segment RQRR qui n'existe plus (ex. le bout d'une
rue érodé par le littoral), dont la géométrie est à corriger ou dont le discriminant manque (ex. une
section d'une rue en plusieurs parties, le discriminant étant donné dans la note) ou diffère de celui
d'Odonymie Québec (ex. `Havre-Aubert` pour `Île de Havre-Aubert`), ou dont l'odonyme n'est pas un nom de
rue standard ou est incorrect (ex. `Le 47` pour `Route Transanticostienne`), ou qui porte le nom d'une autre rue
que la sienne (ex. `Rue les Érables` sur un segment du `Chemin de l'Île-Roussin`, le nom étant donné dans la note), et une voie OSM absente du RQRR (sa
géométrie OSM donnant le segment à ajouter), sont signalés depuis la carte, avec une note (table
`reported_differences` du schéma RQRR). Contrairement à une différence ignorée, qui accepte une
différence avec OSM, un signalement est une erreur du RQRR. Un segment ou une voie signalé n'est plus
comparé à l'autre source, jusqu'à ce que sa géométrie change lors d'un nouvel import. Une voie OSM entièrement
dans la tolérance des segments du RQRR signalés pour porter le nom d'une autre rue ne diffère pas non plus:
son nom est le bon. Quand le nom RQRR d'un tel segment n'est pas combiné, sélectionner le segment propose
les rues par lesquelles remplacer ce nom, ce qui ajoute le RQRR à la rue du bon nom. Un segment ou une voie à moins de 100 m d'un segment ou d'une voie de la même rue ignoré
ou signalé, dans l'une ou l'autre source, ne diffère pas non plus: une décision couvre les morceaux de la
même différence, ex. les voies OSM d'une intersection reconfigurée une fois ses segments RQRR signalés pour
leur géométrie (une voie OSM sans son discriminant diffère toujours). Une différence est celle de la rue, pas
d'une source: les segments et les voies OSM du même nom dans la tolérance d'un segment ou d'une voie de l'autre
source qui diffère diffèrent aussi, ex. les segments RQRR d'une rue reconstruite ailleurs, qui longent sa voie
OSM tracée comme elle est maintenant et sont alors ceux à corriger. Les signalements
d'une municipalité sont exportés en GeoJSON, avec l'`identifiant_unique_reseau_routier` du RQRR ou
l'`osm_id` d'OSM, les odonymes, le type de correction et la note. Les signalements de même source, type,
note et nom de rue dont les géométries se touchent forment une seule correction, ex. les segments d'un
chemin coupé à chaque pont: ils ont le même numéro d'`intervention` dans l'export et comptent une fois
dans le rapport de la municipalité. Sur la carte, un clic avec la touche Maj
ajoute un segment ou une voie de la même source à celui sélectionné, et l'action choisie dans le menu est
enregistrée pour tous une fois groupés; sélectionner plus tard l'un d'eux sélectionne de nouveau les autres de sa
correction, ou ceux ignorés avec lui (même nom de rue, géométries qui se touchent). Un clic avec la touche
Maj ne change que la sélection, et aucune action ne peut être choisie tant qu'elle n'est pas groupée: le
menu du clic droit sur l'un des segments ou voies sélectionnés en fait un groupe et donne à tous l'action
déjà enregistrée pour le premier sélectionné (« Grouper les segments et les actions associées »). Sur un
groupe, ce menu retire celui du clic du groupe avec cette action, que les autres gardent (« Retirer du
groupe »), ou retire cette action de tous (« Supprimer le groupe de segments et les actions associées »).
Le même menu de la rue sélectionnée
ignore sa différence, la signale, ou les deux (ex. une différence de géométrie acceptée et un
discriminant à corriger), et enregistre aussi une voie OSM à corriger dans OSM (`osm_fix`, non
exportée), pour répartir les corrections OSM entre plusieurs personnes ou dans le temps. Il reporte aussi
une différence (`postponed`, non exportée), ex. une rue proposée ou en construction qu'une seule source a:
la différence revient après un an, ou quand la géométrie change. Une rue du RQRR dont tous les segments
sont reportés n'est pas combinée: elle est listée à part (« Reportées ») d'ici là, et n'est pas une rue à
corriger. Une voie OSM
dont le nom diffère peut aussi être conservée telle quelle (ex. un nom usuel), sans la signaler comme
manquante dans le RQRR. Un discriminant manquant ne peut pas être ignoré: une voie OSM proche d'un
segment RQRR du même nom avec discriminant diffère jusqu'à l'ajout de son `official_name`, même si sa
différence a été ignorée. Les noms doivent avoir exactement la même graphie (casse, accents, `œ`). Le nom
RQRR prend la graphie du nom corrigé de sa rue combinée quand ils ne diffèrent que par elle (ex.
`Rue des Œillets` d'Odonymie Québec pour le `Rue des Oeillets` du RQRR): un `name` OSM avec `oe` diffère
alors.

**Rues complètes.** Une rue combinée est complète quand elle est dans le RQRR et dans OSM sans différence
entre les deux, et qu'elle n'est ni ignorée ni en erreur. Une rue dans une seule des deux est complète une
fois son absence de l'autre acceptée: les différences de toutes ses voies OSM, ou de tous ses segments
RQRR, sont ignorées ou signalées au ministère (une voie OSM à corriger dans OSM et une différence reportée ne le sont pas). Elle est à
valider de nouveau quand la géométrie de l'un d'eux change, ou quand un autre segment ou une autre voie
prend son nom. Un signalement compte pendant un an: la source peut avoir été corrigée depuis, la rue est
alors à valider de nouveau et n'est plus cochée comme signalée dans les listes, jusqu'à un nouveau
signalement. Seules les adresses d'une rue complète sont comparées à OSM.

**Corrections d'Odonymie Québec signalées à la Commission de toponymie.** Un odonyme d'Odonymie Québec
sans le discriminant des rues RQRR de ce nom (ex. `Chemin de Gros-Cap` pour
`Chemin de Gros-Cap (Cap-aux-Meules)`) rend ces rues à vérifier. Il est signalé avec une note depuis la
liste des rues à vérifier (table `reported_differences` du schéma Odonymie Québec), et les signalements
d'une municipalité sont exportés en GeoJSON avec la géométrie des segments RQRR.

**RQA lié au RQRR.** Chaque adresse RQA actuelle donne son segment routier RQRR
(`identifiant_reseau_routier`, avec son côté `cote_route`) et la séquence Odonymie Québec de son odonyme
(`seqodo`, aussi dans `seqodo_gauche`/`seqodo_droite` du RQRR). Vérifié en 2026 sur les 5 328 065 adresses
RQA actuelles: 5 325 597 (99,95 %) ont un segment, et tous ces segments existent dans le RQRR;
5 318 288 ont le `seqodo` de leur segment et 5 318 131 son nom. Des 115 368 noms RQA distincts d'une
municipalité, 115 364 sont aussi des noms RQRR de la même municipalité (les 4 autres:
`Rue Saint-Patrice Sud` à 21025, `Rue Alexandre-Dion` à 22005, `Avenue Mcclusckey` à 28053,
`Rue du Gaway` à 72015). Les adresses RQA d'une section de rue scindée sont donc celles de ses segments
RQRR (`rqrr_segment_ids`), sans calcul de distance, quand le nom RQA n'a pas de discriminant, ou a celui,
erroné, du nom RQRR de la section (segments rattachés à une rue OSM).

## Étapes

### 1. Noms OSM comparés au RQRR et à Odonymie Québec

Pour chaque way OSM apparié à des segments RQRR (l'étape 2 donne l'appariement):

- `name` est le **nom actuel (usuel)**, celui des panneaux et de la population.
  Le nom officiel va dans `official_name` lorsqu'il diffère.
- **Numéros de route**: lorsque le nom officiel RQRR est une route (p. ex. `Route 344`), le numéro
  va dans `ref`. Si la municipalité utilise un autre nom pour ce tronçon, c'est le `name` et la route
  va dans `official_name` (p. ex. `name=Boulevard Céline-Dion`, `official_name=Route 344`,
  `ref=344`). Sinon, la route est aussi le `name` (p. ex. la périphérie de la rue principale d'un
  village, nommée `Route 132` avant de devenir `Rue Principale` au centre: `name=Route 132`,
  `ref=132`).
- **Ways sans nom**: les carrefours giratoires et certaines bretelles (vers les autoroutes ou entre
  des boulevards à plusieurs voies) n'ont normalement pas de nom.
- **Typographie**: `œ` dans `name` là où l'odonyme officiel l'a (`Rue du Sacré-Cœur`), sans forme
  `oe` dans `alt_name`: Nominatim et Photon trouvent le nom écrit d'une façon ou de l'autre. Un
  `name` avec `oe` est corrigé. Toujours l'apostrophe ASCII `'`, jamais l'apostrophe typographique
  `’`, que les anciens moteurs de recherche ne gèrent pas.
- **Aucune abréviation** dans les tags de nom (`St-`, `Ste-`, `Boul.`, `Ch.`, `Mgr`, etc.).
  Le parseur détecte déjà les abréviations listées dans `rust/shared/src/config/street_names.rs`.
- **Les rues numérotées** sont la seule exception: leur ordinal est toujours abrégé, `1re`, `2e`,
  `3e`, `100e`, jamais `1ère`, `1ière`, `2ième` ou `2ème` (p. ex. `1re Avenue`, `2e Rue`).
- **Noms différents de chaque côté** (noms gauche/droite RQRR différents, p. ex. La Pocatière):
  `name:left` et `name:right`, relativement au sens du way OSM. Les côtés RQRR sont relatifs au sens
  de numérisation RQRR; ils sont donc inversés lorsque le way OSM est tracé dans l'autre sens.
- **Les parenthèses** servent seulement à séparer le discriminant du nom d'une rue, en fin de nom. Les
  discriminants connus d'une municipalité sont ceux du RQRR et du RQA (`discriminant_odonyme`), des
  `official_name` d'OSM et des sections scindées à la main. Un nom de n'importe quelle source ayant d'autres
  parenthèses, p. ex. `Canton Cloridorme (Non-divisée)` (RQRR, RQA), un discriminant abrégé,
  `Rue Beaudoin (P.-a.-T.)` (Odonymie Québec, DGEQ), un numéro de route, `LAURENTIDES (A-15)` (rôle foncier),
  ou un `name` OSM, `Desserte est Chomedey (A-13)`, est invalide: l'interface le dit, ne le combine jamais
  d'elle-même et ne permet pas de le confirmer tel quel. Il est combiné avec le bon nom d'une autre source,
  corrigé dans sa source, ignoré ou reporté. Une rue combinée ayant de telles parenthèses ne peut pas être
  sauvegardée.
- **Discriminants différents de chaque côté** (même nom RQRR avec un autre discriminant à gauche et à
  droite, p. ex. `Boulevard des Laurentides (Chomedey)` et `Boulevard des Laurentides (Vimont)` à Laval
  (65005)): `official_name:left` et `official_name:right`, relativement au sens du way OSM, avec les deux
  noms dans `official_name` en liste séparée par `;`, côté gauche en premier, pour les consommateurs de
  données qui ne lisent pas les tags de côté (le séparateur préféré aux États-Unis pour `name`, voir
  [Key:name:left](https://wiki.openstreetmap.org/wiki/Key:name:left)), et le `name` sans discriminant. Les
  trois tags sont requis et doivent concorder: sinon la rue n'a pas de nom officiel et diffère du RQRR, et
  l'interface dit que ses tags ne concordent pas (`official_names_disagree`). La comparaison prend un nom par côté (`official_name:<côté>`, sinon `name:<côté>`, sinon `official_name`,
  sinon `name`) et ne distingue pas les côtés. La correction depuis l'interface enregistre les trois tags,
  les côtés suivant le sens du way OSM, seulement pour un way qui se termine à 20 m ou moins
  (`ENDPOINT_GAP_TOLERANCE_METERS`) de la fin des segments ayant ces deux discriminants; un way qui dépasse
  doit d'abord être coupé dans OSM, ses tags étant listés pour être copiés.
- **Noms non officiels** présents seulement dans OSM: conservés lorsqu'ils sont légitimes, dans le
  tag approprié (`alt_name`, `loc_name`, `old_name`, `short_name`), au cas par cas.
- **Noms désofficialisés** (Odonymie Québec): vont dans `old_name` lorsqu'ils sont encore connus de
  la population. TODO: comment décider qu'un nom est encore connu, et si `old_name` est le bon tag,
  reste à discuter avec la communauté OSM du Québec.
- **Discriminant**: jamais dans `name`, qui reste le nom des panneaux. L'odonyme RQRR complet
  avec son discriminant va dans `official_name`, comme tout nom officiel différent de `name`
  (p. ex. `name=Boulevard des Laurentides`, `official_name=Boulevard des Laurentides (Chomedey)`).
  L'import apparie le nom RQRR avec `official_name` lorsqu'il existe, sinon avec `name`, tout comme la
  validation. Les sources sans discriminants (rôle foncier, DGEQ, ODA de Statistique Canada) n'ont que
  le nom sans discriminant: pour une rue RQRR avec discriminant, leur rue du même nom compte pour
  chaque rue RQRR, et leurs adresses sont liées à la plus proche ou, le long d'un segment ayant un autre
  discriminant de chaque côté, à celle de leur côté. Une rue OSM est liée à celle que son `official_name`
  nomme, sinon à la plus proche; ces liens sont recalculés après chaque téléchargement OSM. Tout
  discriminant va dans OSM, qu'il vienne du RQRR, du RQA ou d'Odonymie Québec, ou qu'il ait été choisi à la
  main dans ce projet pour être proposé au RQRR: entre parenthèses dans le `official_name` de la rue, et dans
  le `addr:city` des adresses de cette rue. L'adresse d'une rue sans discriminant a le nom officiel de sa
  municipalité dans `addr:city`. À Laval, toutes les adresses l'ont, leur ancienne municipalité étant dans
  `addr:suburb` (voir [Methodology-Addresses.fr.md](Methodology-Addresses.fr.md)). Le nom
  homogénéisé n'est pas stocké dans OSM: il est calculé à partir de `name` par le parseur; un
  changement du parseur doit donc être vérifié contre les clés enregistrées (voir les questions
  ouvertes). Les
  discriminants abrégés d'Odonymie Québec pour les villes fusionnées avant les fusions des années
  2000 suivent la même règle: le discriminant va dans `official_name` sans être désabrégé, et il est
  retiré de `name` (p. ex. `name=1re Avenue`, `official_name=1re Avenue (P.-a.-T.)`). Ce sont de rares
  exceptions, non recherchées.
- **Rues projetées et en construction** (`highway=proposed`/`construction`): non modifiées; les
  contributeurs OSM les ajoutent habituellement rapidement.

### 2. Appariement géométrique des segments RQRR et des ways OSM

Une zone tampon autour des segments RQRR et des ways OSM (géométrie stockée par l'import des rues
OSM) donne:

- les segments RQRR sans way OSM (routes manquantes dans OSM);
- les ways OSM coupés au mauvais endroit (un changement de nom RQRR à l'intérieur d'un way OSM, ou
  l'inverse);
- les noms et les ruelles présents seulement dans OSM: légitimes ou non, décidé au cas par cas.

**Extrémités des rues.** Une zone tampon ne contient jamais complètement l'autre source, car les
alignements du RQRR et d'OSM diffèrent souvent de quelques mètres. On compare donc plutôt les
extrémités de chaque rue: pour chaque source, les segments d'une rue (même clé normalisée, noms RQRR
sans discriminant) sont fusionnés, et ses extrémités sont les bouts des lignes fusionnées qui ne sont
pas des intersections; une rue avec des branches a donc plus de deux extrémités. Chaque extrémité à
plus de 20 m (`ENDPOINT_GAP_TOLERANCE_METERS`) de l'extrémité la plus proche de la même rue dans
l'autre source est listée dans l'interface (« Extrémités RQRR / OSM »), de la plus grande distance à
la plus petite, pour une vérification manuelle ou une correction dans OSM: une rue plus longue ou
plus courte dans une source, ou un nom qui change à un autre endroit. Les rues sont comparées au
complet, sans découpage à la limite municipale, et seulement celles présentes dans les deux sources
(les noms différents relèvent de l'étape 1). Les rues ayant un discriminant dans le RQRR sont
exclues: les rues homonymes des anciennes municipalités ont la même clé sans leur discriminant, et
les discriminants sont validés séparément. La comparaison est calculée à la demande (environ 0,2 s
pour Westmount, 30 s pour Montréal); les chaussées séparées et les bretelles d'autoroute donnent des écarts attendus. Chaque écart indique le nom de la rue de
l'autre source à l'extrémité lorsqu'il diffère (souvent une différence de nom plutôt qu'un écart
géométrique) et, lorsque l'extrémité la plus proche est à plus de 50 m, pointe vers le point le plus
proche de la même rue plutôt que vers cette extrémité.

Après la correction d'un odonyme dans OSM, les trottoirs et pistes cyclables adjacents
(`footway=sidewalk`, `highway=cycleway` séparés) doivent aussi être mis à jour.

### 3. Odonymes présents seulement dans les sources d'adresses

Les noms du Rôle foncier sont parfois écrits autrement. Un nom du Rôle foncier absent des autres sources
compte pour la rue des autres sources à laquelle il correspond, lorsqu'une seule rue correspond:

- même nom homogénéisé une fois les tirets remplacés par des espaces (p. ex.
  `Chemin de LA-GRAVEL-POINT` pour `Chemin de la Gravel Point`), et le numéro d'une rue numérotée
  placé avant son générique (p. ex. `AVENUE 13e` pour `13e Avenue`, jamais pour `13e Rue`). Un numéro
  sans suffixe après un générique reste un spécifique dans son nom, comme `Route 132`, mais est comparé
  de la même façon (`Rang 2` pour `2e Rang`). Les deux ordres du même nom
  dans le Rôle foncier comptent pour la même rue;
- sinon, une rue RQRR ou OSM à 100 m ou moins de ses unités, avec le même générique et un spécifique
  semblable à au moins 80 %, sans tirets ni particules (p. ex. `Chemin PATTON` pour
  `Chemin des Patton`).

Les noms homogénéisés ne changent pas. Le Rôle foncier n'a que des adresses: ses unités suivent ces
correspondances partout (adresses de la rue combinée, sections d'une rue scindée, points sur la carte).

Un nom trouvé seulement dans Odonymie Québec est affiché comme ignoré, sans rien enregistrer: une fois
la rue dans le RQRR ou le RQA, la validation y associe le nom d'Odonymie Québec. Les noms trouvés
seulement dans le Rôle foncier, le DGEQ ou l'ODA, ou dans Odonymie Québec avec l'un d'eux, sont revus
manuellement, avec les actions de validation existantes:

- **conserver**: odonyme légitime, à ajouter dans OSM si la route existe;
- **ignorer** (pour la municipalité);
- **associer** à un odonyme déjà combiné (remplacer);
- **ajouter comme alternatif**: le nom devient un `alt_name` de la rue combinée, et du way OSM.

Un remplacement, un nom alternatif ou une correction peut être annulé depuis la liste des rues
remplacées ou corrigées, ou depuis les détails de sa rue cible dans le panneau de gauche: la rue est de
nouveau à vérifier.

### 4. Découpage aux limites municipales

Les ways OSM doivent être coupés exactement aux limites officielles `admin_level=8` (MRNF,
maintenues dans OSM par un autre membre de la communauté). L'outil vérifie que le nœud qui coupe un
way à une limite est sur la limite (à une petite tolérance près), et liste les ways qui traversent
une limite sans y être coupés. Tout way qui traverse une limite doit être coupé, afin qu'après la
validation, les seuls ways mal coupés soient ceux de nouveaux changesets, faciles à corriger à la
pièce.

Les rues OSM et les adresses d'entrées sont téléchargées selon les limites municipales de notre base
de données (Données Québec), et non selon les relations OSM `admin_level=8`, qui ne sont pas encore
toutes corrigées, dans l'interface comme dans le CLI `import-osm`. Un way qui traverse une limite est
stocké dans la municipalité qui contient au moins la moitié de sa longueur. Cela ne doit plus arriver
une fois les ways qui traversent une limite coupés dans OSM.

La table des rues OSM est un instantané temporaire et en lecture seule d'OSM: elle est seulement
remplacée par un nouveau téléchargement (bouton de l'interface ou CLI), jamais modifiée localement.
Toute correction est faite dans OSM, puis téléchargée de nouveau.

### 5. Municipalités bilingues

Dans certaines municipalités (p. ex. Westmount, Mont-Royal), les rues ont aussi un nom anglais. Les
municipalités et arrondissements reconnus en vertu de
l'[article 29.1](https://toponymie.gouv.qc.ca/ct/toponymie-municipale/municipalites-arrondissements/article-29-1.aspx)
de la Charte de la langue française sont stockés dans la table `territoires_bilingues` (remplie par
sa migration, avec les MRC de la liste) et affichés par le validateur lorsqu'ils sont sélectionnés.
Leurs rues reçoivent `name` (français par défaut), `name:fr` et `name:en`. Voir les questions
ouvertes: la source du nom anglais de chaque rue n'est pas encore identifiée.

### 6. Enregistrement des résultats

Les odonymes validés sont enregistrés dans `combined_streets`, avec la présence de chaque source et
leurs clés (identifiants des ways OSM, des segments RQRR, odonyme DGEQ, etc.) dans des tables de
jointure, afin que la validation puisse être rejouée après chaque import de source.

## Questions ouvertes et décisions à prendre

1. **Tag du discriminant.** Le wiki OSM ne documente aucun tag pour cela (pas de
   `Key:name:disambiguation`; taginfo: une seule utilisation de `disambiguator` dans le monde).
   [`official_name`](https://wiki.openstreetmap.org/wiki/Key:official_name) est retenu (voir
   l'étape 1): l'odonyme RQRR avec son discriminant est le nom officiel de la rue, et le tag contient
   déjà le nom officiel qui diffère de `name` (p. ex. une route). Il est préféré à
   [`ref_name`](https://wiki.openstreetmap.org/wiki/Key:ref_name) (nom dans un système externe,
   statut indéfini, surtout utilisé pour les arrêts de transport en commun), à `name:suffix`
   (documenté pour les suffixes directionnels aux États-Unis) ou à une nouvelle clé. Une rue dont le
   nom usuel diffère de l'odonyme officiel n'a qu'un `official_name`, l'odonyme RQRR avec son
   discriminant. L'usage sera documenté sur la
   page wiki du Québec, avec les deux municipalités des Îles-de-la-Madeleine comme exemples.
2. **Stabilité des clés homogénéisées.** Les clés qui relient les rues OSM à la base de données sont
   calculées par le parseur: un changement du parseur ou de `rust/shared/src/config/street_names.rs` peut
   changer des clés et briser ces liens. Un outil doit détecter les clés changées avant qu'un tel
   changement soit fusionné.
3. **Odonymes anglais des territoires de l'article 29.1.** Le champ `linguistic_origin`
   d'Odonymie Québec est l'origine de la partie spécifique (p. ex. « Anglais »), et non une
   désignation bilingue. Westmount a 1 odonyme officialisé dans Odonymie Québec contre 127 noms dans
   le RQRR, et le RQRR n'a qu'un seul nom (générique français) par côté. Une autre source
   (règlements municipaux, Commission de toponymie) doit être trouvée.
4. **Codes `sens_circulation` du RQRR** 3 à 8: signification à confirmer avec le MTMD (voir
   TODO.md).

## Autres cas à couvrir

- `noname=yes` sur les ways OSM dont le segment RQRR n'a pas de nom (sauf les ways sans nom
  ci-dessus).
- Ponts et tunnels: `name` de la route, `bridge:name`/`tunnel:name` pour la structure.
- Chaussées séparées: le nom est sur chaque way de chaussée.
- Tag `source` des changesets (à finaliser): RQRR, RQA, Rôle d'évaluation foncière et Chaire
  Mobilité (`combined_streets` et `combined_addresses`); Odonymie Québec sert seulement à la
  validation, sans import direct; le DGEQ seulement pour certaines rues manquantes, ajoutées
  manuellement.
- Phase des adresses: les adresses sont liées à `combined_streets`, donc leur `addr:street` suit
  les noms validés.

## État de l'implémentation

| Élément                                                   | État                                                      |
| --------------------------------------------------------- | --------------------------------------------------------- |
| Clé normalisée, parsing, expansion des abréviations       | Fait (`street_names.rs`, `config/street_names.rs`)        |
| `œ` conservé dans le nom corrigé, `oe` une fois normalisé | Fait (Odonymie Québec, puis `ligate_oe`)                  |
| Apostrophe typographique `’` remplacée par `'`            | Fait                                                      |
| Actions de validation (conserver, remplacer, alternatif…) | Fait dans l'interface web; manquantes dans `TODO.md`      |
| Import RQRR et inspection des segments dans l'interface   | Fait                                                      |
| Téléchargement des rues OSM depuis l'interface            | En cours (géométrie à rajouter)                           |
| RQRR dans `combined_streets` (`is_in_rqrr`, nom)          | Fait                                                      |
| Tables de jointure vers les clés des sources (ways OSM…)  | Pas encore: clés des sources retirées (`2026_014/015`)   |
| Comparaison des extrémités des rues RQRR et OSM           | Fait (liste du panneau latéral et marqueurs sur la carte) |
| Appariement géométrique (zone tampon)                     | Pas encore                                                |
| Vérification du découpage aux limites                     | Pas encore                                                |
| Modifications OSM depuis l'interface                      | Pas encore (liens vers l'éditeur OSM configuré seulement) |
