# Méthodologie de normalisation des adresses pour la province de Québec

[English version](Methodology-Addresses.md)

Les odonymes (composantes, normalisation, validation entre les sources et correction dans
OpenStreetMap) sont décrits dans [Methodology-StreetNames.fr.md](Methodology-StreetNames.fr.md).

## Aperçu des sources de données

### Sources principales

1. **DGEQ (Directeur général des élections)**
   Contient toutes les adresses résidentielles et non résidentielles, qu'un électeur y réside ou non, avec des numéros d'unité/d'appartement uniques, le numéro civique, l'odonyme, le code postal, le code de municipalité et le nom de la municipalité postale (qui peut différer du nom officiel de la municipalité). Pas encore publiquement disponible.

2. **Rôle foncier**
   Provenant de Données Québec, la version enrichie par la Chaire Mobilité, Polytechnique Montréal, fournit les adresses à l'échelle des propriétés, stockées dans PostGIS. Source obligatoire.

3. **Référentiel québécois des adresses (RQA)**
   Base de données officielle provinciale des points d'adresse (MRNF), fichier GPKG/CSV mensuel. Stockée dans PostGIS. Remplace l'ancienne source Adresses Québec / GéoBâti.

4. **OpenStreetMap**
   Les rues et les adresses sont importées d'OSM avec l'API Overpass.
   Seules les adresses ajoutées sur les entrées sont importées. Tout autre nœud/polygone d'adresse est ignoré pour l'instant. TODO : ajouter les autres nœuds/polygones d'adresse et agréger les POI à l'entrée la plus proche (entrance=yes|home|shop|main)

5. **Données de référence des municipalités**
    - Liste des municipalités avec leurs codes et noms, stockée dans PostGIS par la Chaire Mobilité, Polytechnique Montréal
    - Essentielle pour garder les adresses uniques à l'intérieur des limites municipales
    - Une adresse peut se répéter dans plusieurs municipalités, mais avec des codes postaux différents

6. **API de Postes Canada**
    - Fournit des services de validation et de vérification des adresses postales
    - Aide à garder la cohérence avec les normes postales nationales
    - Les adresses postales (avec code postal) et civiques (sans code postal) peuvent différer, quoique rarement

7. **Odonymes de la Commission de toponymie du Québec**
    - Base de données des odonymes officiels, avec les codes de municipalité (certaines municipalités peuvent choisir un odonyme différent, comme le boulevard Céline-Dion à Charlemagne, que le gouvernement du Québec ne reconnaît pas parce que Céline Dion est toujours vivante : le nom officiel serait Route 344). Les odonymes désofficialisés sont aussi importés pour la validation.
    - Stockée dans PostGIS

8. **Adresses de Statistique Canada**
    - Toutes les adresses du Canada devraient y être, mais aucune analyse de la qualité ou des normes de ces données n'a été faite. TODO : analyser et intégrer ces données

## Points clés

### Règles d'unicité et formatage des adresses

- Les adresses doivent être uniques dans chaque municipalité (numéro d'unité/d'appartement, numéro civique, odonyme, incluant l'orientation, aussi appelée direction : Nord/Sud/Est/Ouest ou Nord-Est/..., et le générique : Rue, Allée, Avenue, etc.). À cause des fusions municipales, ce n'est toutefois pas toujours le cas, surtout à Montréal, Laval, Longueuil et Québec. Dans ces cas, le nom de l'arrondissement ou de l'ancienne ville doit aussi servir à distinguer les adresses.
- Les adresses civiques peuvent avoir un suffixe (habituellement une lettre, comme 123A, rue des Cascades), où A est le suffixe et 123 le numéro civique. Le numéro d'unité précède le numéro civique (100-123 rue des Cascades), où 100 est l'unité et 123 le numéro civique (formatage par défaut de Postes Canada). Les unités peuvent aussi avoir un suffixe, comme 100A-123, rue des Cascades.
- Un suffixe civique est une lettre, écrite immédiatement après le numéro civique (123A), ou une fraction : ½ est écrit immédiatement après le numéro civique (123½), 1/2 après une espace (123 1/2). Dans le `numero_municipal_suffixe` du RQA :
    - Un nombre est une unité : certaines adresses du RQA ont leur unité dans le suffixe (38 et 1 pour l'unité 1 du 38 chemin Park à Grosse-Île, qui se lirait 381). Elles sont combinées comme unités.
    - Tout le reste (p. ex. B6, affiché après une espace : 123 B6) est invalide : l'adresse du rôle foncier ayant ce numéro civique n'est pas combinée tant que l'adresse du RQA n'est pas placée à la main dans l'unité ou le suffixe, ou reportée.
- Seules les unités du rôle foncier de la vue `pr_used_units` sont utilisées par la validation des adresses, avec le filtre de la couche du rôle foncier de la Chaire Mobilité : non ignorées (`is_ignored`), pas des codes d'utilisation 4215 et 4111, et avec une valeur de bâtiment, des logements, ou un code d'utilisation de 1000 à 4499 ou de 4700 à 7999. Les autres, comme un bâtiment en construction (il aura son adresse dans un prochain rôle foncier), sont considérées comme absentes du rôle foncier.
- L'unité d'évaluation du RQA (`matricule_unite_evaluation`, `Inconnu` lu comme absent) est la fin de l'`id_provinc` de l'unité du rôle foncier, après son code de municipalité; le rôle foncier regroupe les unités des territoires non organisés d'une MRC sous un code `NRxxx`, sans municipalité : elles reçoivent le découpage municipal (territoire non organisé ou municipalité) qui les contient. Une adresse du RQA et une unité du rôle foncier sont reliées par ce matricule dans la même municipalité. Une adresse du RQA est d'abord jumelée à l'adresse de cette unité au même numéro civique et suffixe, quel que soit l'odonyme dans le rôle foncier; une adresse du rôle foncier dont le numéro civique n'est pas au RQA sur sa propre rue prend la rue des adresses du RQA de son unité à ce numéro civique (odonyme écrit autrement, ou rue en sections sans lien).
- Les unités du RQA ne sont combinées sur le point du rôle foncier que si elles le partagent (`Étalement Vertical` ou sans type d'unité). Une unité ayant son propre point (`Étalement Horizontal`, p. ex. maisons en rangée) reste une adresse combinée à son point du RQA.
- Différences avec le guide d'adressage du MRNF (Bonnes pratiques d'adressage) : le suffixe civique est collé au numéro (55A, et non 55 A), ½ est gardé comme caractère Unicode et collé (38½), les doubles suffixes en lettres (55AA) sont invalides pour l'instant, le discriminant est entre parenthèses plutôt qu'entre crochets (Rue Principale (Fatima)), et l'orientation est une composante distincte plutôt qu'une partie du spécifique.
- Une adresse du rôle foncier dont les lettres civiques sont des nombres est une plage d'unités (38, lettres 1 à 3 : unités 1 à 3 du 38), combinée avec les unités du RQA à ce numéro civique. Les unités de la plage absentes du RQA à ce numéro civique (2-38 quand le RQA a 1-38 et 3-38) sont affichées dans la validation des adresses; celles présentes dans OSM (addr:unit) sont des adresses combinées, OSM étant la source de vérité.
- Une adresse courante du RQA sans adresse du rôle foncier à son numéro civique sur sa rue, ni unité du rôle foncier à ce numéro civique reliée par son matricule (p. ex. un parc), est affichée comme non combinée à son point RQA dans la validation des adresses, à ignorer, reporter, signaler ou accepter : elle devient alors une adresse combinée à son point RQA, sans le rôle foncier comme source. Acceptée avec un suffixe civique d'une lettre et sans unité (1B), elle est une adresse combinée avec son suffixe, présente dans OSM avec son suffixe dans le numéro, peu importe les autres adresses du RQA à son numéro civique (1A est une autre adresse, avec sa propre décision). Chaque unité de son numéro civique est une adresse du RQA avec sa propre décision : la décision sur l'une peut être donnée d'un coup aux autres sur son point. Celle sur un terrain vague (catégorie TEVA du RQA) dont le numéro civique n'est pas non plus sur sa rue dans OSM est ignorée automatiquement, sans décision enregistrée : aucune source n'y a de bâtiment. Une décision prise à la main a priorité.
- Une adresse du rôle foncier dont le point de l'unité est plus près d'une autre rue OSM, alors que son point RQA est le plus près de la rue de l'adresse, n'est pas combinée : le point de l'unité est sur le mauvais terrain, à corriger dans le rôle foncier : une fois son point RQA accepté à la main, elle est combinée et l'unité est signalée au rôle foncier corrigé de la Chaire Mobilité avec le point RQA. À l'inverse, le point RQA est sur le mauvais terrain : l'adresse est combinée au point de l'unité, avec un avertissement, le point RQA étant à signaler. Dans les deux cas, seulement si les deux points sont à plus de 10 m l'un de l'autre : plus près, ils sont sur le même terrain, près d'un coin.
- Un odonyme du rôle foncier sans discriminant correspondant à des rues homonymes de la municipalité (Rue Cherrier (Montréal) et Rue Cherrier (L'Île-Bizard)) est sur celle dont les segments du RQRR sont les plus près du point de l'unité : le même numéro civique sur une autre rue homonyme est une autre adresse. Distances aux rues, et non aux points RQA, pour qu'une maison loin de sa route à la campagne y reste.
- Les sections d'une rue scindée dont le discriminant est seulement proposé au RQRR (voir [Methodology-StreetNames.fr.md](Methodology-StreetNames.fr.md)) ont le même odonyme dans le RQA. Une adresse RQA sans discriminant est sur la section ayant son segment routier (`rqrr_segment_ids`), et son odonyme est comparé avec le discriminant de cette section entre parenthèses (Chemin Central (Cap-aux-Meules)), comme le RQA écrit ses propres discriminants : le même numéro civique sur deux sections donne deux adresses, chacune comparée à l'adresse OSM de sa section (`official_name` de la rue OSM). Le discriminant n'est pas dans le `addr:street` de l'adresse ajoutée à OSM, et son `addr:city` reste le nom de la municipalité postale.
- Une adresse du rôle foncier dont le numéro civique est loin de ceux des adresses du RQA de sa rue autour du point de son unité (aucun proche parmi au moins deux), son adresse RQA étant plus loin sur la rue, n'est pas combinée : son odonyme, son numéro civique ou son point est erroné dans le rôle foncier (p. ex. 5703 boulevard Rosemont au coin de la rue De Normanville, dont les voisins sur le boulevard Rosemont sont 1274 et 1276). Une autre rue autour du point ayant un numéro civique proche de même parité est suggérée comme sa rue. Son numéro civique peut être accepté à la main : elle est alors combinée. Sinon, son erreur peut être signalée au MAMH, qui produit le rôle foncier, avec son autre décision (p. ex. reportée jusqu'à ce que l'unité change dans le rôle foncier) : seules les erreurs signalées sont exportées (« Exporter les signalements MAMH »), avec la raison de la décision.
- Une plage de numéros civiques du rôle foncier sans lettres civiques ni unité (7 à 19) est une adresse combinée au point de son unité pour chaque numéro civique de la plage de la parité de son début présent au RQA (7 et 9; les numéros pairs et impairs sont de chaque côté de la rue, dans des plages distinctes, dans presque tous les cas), sauf les numéros civiques d'autres unités sur la même rue (p. ex. un terrain voisin), et non sur une autre rue homonyme (voir plus haut). Les autres présents dans la DGEQ ou OSM (13, 15) et les bornes de la plage (19) sont listés avec des cases à cocher dans la validation des adresses : un numéro coché est conservé comme adresse combinée et signalé au RQA comme adresse manquante. Les plages avec lettres civiques ou unités, les très longues plages et les numéros d'une plage ayant un suffixe civique ou des unités au RQA ou dans la DGEQ sont seulement affichés avec un avertissement pour l'instant (TODO).
- Les corrections à signaler au RQA (suffixe numérique ou invalide, unités d'une plage du rôle foncier absentes du RQA) ne sont exportées de la validation des adresses (« Exporter les signalements RQA ») que si « À signaler au RQA » est choisi à la main sur l'adresse, avec l'autre décision et sa raison.
- Décisions sur les adresses non combinées automatiquement (table `combined_address_decisions`), chacune avec une raison optionnelle. Une adresse du rôle foncier peut être reportée. Une adresse du RQA avec un suffixe civique invalide peut aussi être placée dans l'unité ou le suffixe. Une adresse reportée est à revalider plus tard, quand les données changent : en construction, ou pas encore dans les données officielles (p. ex. absente du RQA). La version de sa source est enregistrée avec la décision (date de modification de l'adresse du RQA, empreinte de l'unité du rôle foncier et de ses adresses) : quand elle change, une adresse reportée toujours non combinée est de nouveau listée comme non combinée, à revalider, avec la raison du report. Une adresse peut aussi être ignorée (à ne pas combiner, p. ex. un terrain sans bâtiment) : son numéro civique est alors ignoré sur sa rue dans toutes les sources, avec tout suffixe civique ou unité, peu importe l'adresse source sur laquelle il a été ignoré (table `combined_ignored_addresses`). Une adresse ignorée peut devenir une vraie adresse plus tard (p. ex. un terrain vague construit depuis) : une empreinte de ses adresses dans chaque source (rôle foncier, RQA, DGEQ et OSM) est enregistrée avec elle, faite des champs qui décrivent l'adresse et des dates d'un changement sur le terrain (année d'entrée de l'unité au rôle, année de construction de son bâtiment, date d'entrée en vigueur de l'adresse du RQA), pas des dates d'un changement des données. Quand l'empreinte d'une source diffère, ou qu'une source reçoit ou perd l'adresse, l'adresse ignorée est de nouveau listée comme non combinée, à revalider, avec sa raison et les sources qui ont changé. Les adresses ignorées et reportées, et celles seulement signalées (au RQA ou au MAMH), ne sont plus listées comme non combinées ni affichées sur la carte, et sont listées à part avec un bouton pour retirer la décision. La validation des adresses d'une municipalité est complète quand il ne lui reste aucune adresse non combinée, sans décision et non signalée : l'interface le vérifie sur demande dans toute la municipalité, peu importe la vue de la carte.
- L'adresse OSM d'une adresse combinée qui en diffère (étiquettes d'adresse, point plus loin que la tolérance, autre section de la rue) peut être acceptée telle quelle à la main, p. ex. un `addr:city` vérifié à la main pour une adresse sans code postal du RQA : l'adresse est alors présente dans OSM, peu importe la différence. Une empreinte de l'adresse OSM (ses étiquettes et son point) est enregistrée avec la décision : quand l'adresse OSM change, elle est de nouveau comparée à l'adresse combinée. Cette décision est conservée avec l'autre décision de l'adresse. Plusieurs points OSM avec la même adresse restent à corriger dans OSM.
- Il y a deux formats d'adresse (on ne traite pas les adresses rurales, les cases postales ni les adresses du personnel militaire) :
    - Civique : [Unité?][Suffixe d'unité?]-[Numéro civique][Suffixe du numéro civique?]-[Odonyme corrigé], [Nom de la municipalité], [Nom de la province], [Nom du pays].
    - Postale : [Unité?][Suffixe d'unité?]-[Numéro civique][Suffixe du numéro civique?]-[Odonyme postal], [Nom de la municipalité postale ou de l'ancienne ville utilisée pour l'adressage postal], [Nom de la province], [Nom du pays], [Code postal]. Le nom du pays Canada ne doit pas être inclus pour un envoi au Canada.
- Les mêmes composantes d'adresse (unité, numéro civique, odonyme) peuvent exister dans des municipalités différentes, mais devraient avoir des codes postaux différents (et l'odonyme devrait inclure un discriminant, voir plus haut)
- Des codes postaux différents sont requis pour des adresses identiques dans une même municipalité, quoique rarement (arrive au moins une fois à Laval : adresse exactement identique sauf le code postal, mais ancienne ville différente)

### Structure de la base de données

- Implémentation PostGIS pour la gestion des données spatiales
- Traitement par municipalité
- Séparation des numéros d'unité/d'appartement pour les immeubles à plusieurs unités, bien que toutes les unités ne soient pas publiées, surtout pour les bâtiments non résidentiels/commerciaux/industriels
- Table des rues combinées qui consolide les odonymes validés de toutes les sources
- Suivi de la validation pour les pistes d'audit et l'historique des décisions
- Statuts sur les rues combinées (`is_ignored`, `is_errored`, `is_missing_discriminator`, avec leur raison) pour éviter de retraiter des entrées invalides connues ; une rue ignorée dans toutes les municipalités n'a pas de code de municipalité

### Assurance qualité

- Le processus de validation interactif assure une supervision humaine pour les cas ambigus
- Des algorithmes de similarité aident à trouver les correspondances possibles entre les sources
- La conservation des champs propres à chaque source garde la traçabilité des données
- Journalisation complète de toutes les décisions de validation
- Revalidation future des rues projetées ou en construction
