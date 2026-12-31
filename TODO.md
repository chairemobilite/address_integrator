# TODO

## Imports, tests and street names

- [x] Add an integration test for `import-quebec-toponyms`, the only import CLI without one (see stat_can_oda integration tests)
- [ ] fix rust tests to be able to remove --tests -- --test-threads=1 from command line (make them parallelizable)
- [x] Some street names in property registry has latin accents, others not (latin characters are correctly dealt with already). Street name is usually in uppercase and the generic with numbers can be reversed (Avenue 3e instead or 3e Avenue). We need to be able to deal with these issues
- [ ] Property registry numbered streets still not matched to the other sources, to validate by hand for now. Measured on 2026-12-08 in 8 municipalities (2005, 2028, 63060, 96040, 36033, 5032, 94068, 29073): another orientation or discriminator (`Rang 2 Sud` for `2e Rang`), another generic (`Rang 10E Est` for `Chemin du 10e-Rang Est`), several spellings of the number in the other sources (`Rue 1E` with `1re Rue` in Saguenay, 94068), and free text (`1 ERE AVE DOMAINE PATRY` for `1re avenue du Domaine-Patry`: 379 of the 880 names of Sainte-Julienne, 63060). A number without suffix after its generic (`Rang 2` for `2e Rang`) and a reversed one with its suffix (`AVENUE 3E`) are matched
- [ ] Deal with street names that are different left and right on municipal boundaries (RQA is address-centric; reassess with points rather than left/right route sides). Once the OSM streets are cut at the boundaries, also handle the streets with a distinct name on each side which are near the boundary or only approximately on it
- [ ] Keep the history of the RQRR as for the RQA (`address_versions.rs`, `address_history.rs`): the first and last version of each road segment (`identifiant_unique_reseau_routier`), the changes between two versions (street names, discriminators, municipalities, geometry, traffic direction, classification) and their summary in the report of each municipality, with at least one complete file kept per year. Check first that the identifiers are stable from one version to the next. `yarn import:rqrr` replaces the segments without comparing them and does not keep the downloaded file, while only the latest version is published and `yarn backup:others` leaves the segments out: until then, keep the zip of each version
- [ ] Remove created_at and updated_at from the types and mappers still having them (Quebec odonyms, StatCan ODA)
- [ ] Use the alt_names array in combined streets table and deal with osm alt names (separately or they must match, trigger warning/error if they do not?)
- [x] test edit action/validation/combined
- [x] add tests to the actions and db queries associated with them
- [ ] Streets in sections (same name, distinct discriminators): move a RQRR road segment by hand from one section to another, and split two sections less than `SPLIT_STREET_DISTANCE_METERS` apart. The sections of the UI (`SplitStreet.tsx`) come from the automatic grouping only: parts can be merged by giving them the same discriminator, nothing else. The rest is done: the sources without discriminator are spread on each RQRR street and their addresses linked to the nearest one, the street is split on the map with suggested discriminators (`rqrr_segment_ids`)
- [ ] Streets in sections: list the civic numbers present on more than one section of a street. The same civic number on another section is now another address, on the nearest section (`homonyms.rs`), and the units not linked to a section are listed with their candidate sections (`doubtful_addresses.rs`), but nothing lists the duplicates to check them
- [ ] addresses: list the errors in the OSM data (civic numbers not starting with integers, municipalities not found in quebec municipalities or postal city names, etc.). For now the import only counts the addresses left out as incomplete, and the address validation shows the OSM addresses to check against a combined address
- [x] addresses: deal with ranges of civic numbers and suffixes in property registry

## Analyze and validate RQRR segments with a different street name on each side (same municipality)

Compare with OSM, RQA, DGEQ, property registry, Canada Post and the Commission de toponymie (Odonymie Québec), then report the confirmed errors to the MTMD/MRNF.

- [ ] Saguenay (94068): Chemin Saint-Roch (left) / Rang Saint-Roch (right), 5 segments
- [ ] Saint-Anaclet-de-Lessard (10030): Chemin de l'Étang (left) / 3e rang de Neigette (right), 5 segments
- [ ] Val-d'Or (89008): Chemin du Rapide-Sept (left) / Chemin du Lac-Clair (right), 4 segments
- [ ] La Pocatière (14082): Chemin de la Station (left) / Avenue de la Gare (right), segments 113836, 122309, 123444 (RQA addresses follow the same split: 11 left, 28 right), and segment 115270 (2 km, no address): 2e Rang Ouest (left) / Avenue de la Gare (right)
- [ ] Warwick (39077): Rue des Buttes (left) / Rang des Buttes (right), 3 segments
- [ ] List all the other cases in the province (query: same municipality on both sides, no discriminator, different recomposed odonyms)
- [ ] RQRR discriminator not in its recomposed odonym: segment 110647 in 89040, "Chemin Forestier (Rivière Camachigama)" with discriminator "cam"
- [ ] RQRR abbreviated discriminator in Montréal (66023): "Rue Saint-Louis (Ste-Geneviève)"
- [ ] RQRR streets in several parts more than 100 m apart without discriminator (listed "À vérifier" in the UI): add a discriminator to each part, then propose them to the RQRR. Les Îles-de-la-Madeleine (1023): Chemin Massé, Chemin Arsenault, Chemin Central, Chemin du Parc, Chemin du Rivage and Chemin Forest split in the UI, their discriminators remain to propose to the RQRR. Chemin des Chalets is one street (its two parts are linked by a path along the beach): confirmed, nothing to report
- [ ] Confirm the RQRR `sens_circulation` codes in the official documentation (inferred: 0 two-way, 1 one-way along the digitization, 2 one-way against it; 3 to 8 unknown)
- [ ] Validate the one-way streets and the other attributes between RQRR and OSM, on all the segments. A sample matched to the nearest OSM street of the same name within 15 m confirms codes 0, 1 and 2 (about 90%), but has too few matches for codes 3 to 8 (e.g. Rue Laurier in Laval (65005): codes 3 and 6, one-way in OSM). Download again first the OSM streets imported before the traffic direction was stored (`oneway` null, e.g. 12 885 of the 13 018 streets of Laval)

## OSM edits after a street name correction

- [ ] Once a street name is corrected in OSM, update its adjacent sidewalks (`footway=sidewalk`) and separate cycleways (`highway=cycleway`) too (see Methodology-StreetNames.md)

## Street validation UI

- [ ] To decide: add a button for the `ignoreAll` action, accepted by `streetValidation.action`, or remove it from the API: it ignores the name in the whole province, including the municipalities already validated (see `AUDIT_TODO.md`, section 4.6)
- [ ] To decide: save "validate later" in the database (the terminal validator did; skipping a street in the UI is not saved)
- [ ] After an OSM download, the UI only runs `refresh_completeness`; the terminal validator ran `update_osm_names_in_combined_streets` and `cleanup_obsolete_osm_validations` (`db/combined/osm_sync_queries.rs`, kept without caller). Verified on 2026-12-08 in 1023, 1042 and 98020: no effect on the results, the differences between the RQRR and OSM being computed from the OSM streets themselves. `osm_name` keeps the spelling of the validation for 8 streets of 1023 corrected in OSM since (`Chemin Noel` for `Chemin Noël`), and `is_in_osm` is false for 11 ignored streets now in OSM. Call the first query after a download or remove both (the cleanup deletes streets still in the RQRR: it does not read `is_in_rqrr`)
- [ ] Add a button in the UI to fill the `combined_addresses` table of a municipality once its addresses are validated, from the addresses matched on the map (`matched_addresses/`). The table is empty for now, even for the completed municipalities (1023, 1042, 98020): its writer (`combined_addresses_queries.rs`) is kept without caller, and `survey-address-matcher` reads it, so the survey mailings cannot be checked against it
- [ ] Link by hand (`method = manual`) the doubtful source links, listed as « Section douteuse » in the address validation (e.g. 371 Route 199 in 1023, 204 m from Route 199 (Fatima)): the manual links are read (`source_links`) but nothing writes them; a RQA address with the same civic number near the unit could suggest the section

## Methodology

- Import all data from données Québec
- Import property registry updated at main entrances by Chaire Mobilité (with schema from Chaire)
- Detect all changes in boundaries (découpages administratifs) and export report in md format
- Detect all changes in odonymes and export report in md format
- Deal with changes that affect combined addresses (TODO)
- Fetch OSM street names in municipality
- Create homogenized street names in all sources

## Toponymie Québec

- [ ] Import the official toponyms (Données Québec CSV, about 26 MB) for the villages, hamlets and localities with their coordinates, to suggest them near the sections of a street to split. Only the desofficialized toponyms are imported (`import-quebec-toponyms`), for the names of the former municipalities

## Desofficialized names (Odonymie Québec)

- [ ] Ask the Quebec OSM community: put the desofficialized names still known by the population in `old_name`? How to decide that a name is still known?

## Addresses (MRNF addressing guide)

- [ ] Double letter civic suffixes (55AA, 55AB): invalid for now, to handle later
- [ ] Convert ½ to 1/2 (and back) on demand, e.g. for exports
- [ ] Flag the generics outside the guide's list of 16 (Allée, Avenue, Boulevard, Carré, Chemin, Côte, Cours, Croissant, Impasse, Montée, Place, Promenade, Rang, Route, Rue, Ruelle)
- [ ] Flag civic number 0 (367 RQA addresses)
- [ ] Add by hand a unit to an existing civic number, or a new address, as an « Ajoutée » source keyed like the others so a later RQA, DGEQ or property registry import finds it
- [ ] Combine the RQA units of a property registry unit range (38, letters 1 to 3, still not combined)
- [ ] Validate again a kept address (`keep`) which is no longer shown as kept on the map: combined with a RQA address since, or without feature of its own (a unit at the point and address of another one). It stays reported to the RQA as missing and is not listed among the addresses to validate (`kept_addresses_features`, `is_to_validate`)
- [ ] Validate whether the addresses removed from the RQA (map button of the address validation, see `address_history.rs`) are really gone (no building on imagery, not in the property registry, the DGEQ or OSM) or still exist, with a decision saved for each one. They are left out of the matched addresses (`is_ended_sql` in `matched_addresses/rqa.rs`). An address still existing would be reported to the RQA
- [ ] Raise `MAX_LETTER_UNITS` (100) in `matched_addresses/pr.rs` if longer unit ranges exist
- [ ] Accept an address without street: several houses on islands have the name of the island instead of a street (e.g. L'Île-d'Anticosti, 98020). Handle them apart from the combined streets, with a combined place (`addr:place` in OSM) instead of a combined street, so that the address is compared with OSM and exported without a complete street

## Addresses without unit of the buildings with units

The RQA almost always has an address without unit at a civic number with units: at 140 702 of the 141 191 civic
numbers with at least 2 units, 31 852 of them with at least 10 (2026-12-25). In a residential tower, it usually
exists on paper only: the mail carrier puts each envelope in the mailbox of a unit, so the letters of the OD
survey sent to the address without unit are refused or lost.

- [ ] Tell from the sources themselves (RQA, DGEQ, property registry), the largest buildings first, whether the
      address without unit is a delivery address, or only the building of its units: a house with a second dwelling
      has a real one
- [ ] Keep the result and its date with the address without unit in `combined_addresses`, and leave out of the
      survey mailings the ones which are not a delivery address; the ones not checked yet are listed apart

## Property registry points in iD

- [ ] Laval (65005) has no check mark in the street validation (last saved on 2026-12-24), without which iD refuses to
      place its points (branches `feat/registry-validated-streets`): download its OSM streets again, since `Quad` and
      `Futur A-19 Sud`, in OSM only and postponed (`future`), are probably no longer there, then check whether they
      leave the combined streets. Its queue also has 70 streets missing from a required source, besides those in
      Odonymie Québec only (e.g. `Rue PROJETEE (CHOMEDEY)`, the service roads of the A-440): decide on the ones neither
      reported nor postponed

## Warnings of iD to settle before a sector is complete

- [ ] Each warning of the two sections below keeps its municipality or sector (borough, former municipality) from being
      complete, until the user corrects it or marks it as checked. The warnings are listed for the whole sector by the
      API, not only for the map: import the points of interest and the entrances of OSM first, the local copy having only
      the addresses. Until all of them exist, iD does not tell that a sector is complete

## Points of interest of OSM and their doors

A node of OSM is a door when it is an entrance or has only an address. Anything else on it makes it a point of interest,
linked to one door at most. A point of interest which is an area or on a building (school, hospital, shops of an indoor
mall) is linked to its only `entrance=main` or, when it has several, to the one with `routing:entrance=main`, which should
be unique. This door can be on the outline or inside, e.g. under a portico which is part of the building.

- [ ] Warn about an area without such a door, or with several of them
- [ ] Link each point of interest to its door, by its address first: chosen as the nearest door, the check of the distance
      below would always pass. Without address, propose the nearest door, to confirm by hand
- [ ] Check its address against the one of its door: missing, different or incomplete, each with its own style and warning
      in iD. A door without address (most of the entrances) is compared by the addresses of the units and RQA points on it
- [ ] Check its distance to its door: nearer than any door with another address, and at most 20 m, to adjust later. From its
      outline when it is an area, not from its center

## Addresses of OSM to correct in iD

- [ ] Warn about an entrance which is also a point of interest, e.g. a shop: the maps drawn from OSM show only one of the
      two. Propose to move the point of interest to its own node
- [ ] Warn about an address on a building in Quebec: the addresses are on the doors, more precise. Once the building has its
      doors, move its address to them. A building which is itself a point of interest, e.g. a school, is left out: its
      address is the one of the point of interest
- [ ] Delete the address interpolation lines of a municipality or a sector (borough, former municipality, district of
      Laval) with one button, in a changeset, once it is complete, without any warning left: they stay until then. The
      lines to delete are already found (`rust/backend/src/db/combined/interpolation_lines.rs`); their nodes go with them,
      unless another way uses them

## Changesets of OSM in Quebec

- [ ] Check the OSM changesets of Quebec, to detect the addresses added, moved or deleted by any contributor. The moved RQA
      points linked to an OSM node keep its id and the position it had: a difference tells that a linked address was moved
      or deleted. The additions are only found by following the changesets themselves

## Buildings with several doors in OSM

A large building, e.g. a seniors' residence, often has several doors with the same address in OSM (`entrance=home`
or `main`) for a single property registry point. The closest one is compared with this point, which is enough for
the validation.

- [ ] For the population synthesis, distribute the number of dwellings of the building over all its `home` and
      `main` doors, more realistic than a single origin or destination point: read them directly from OSM by their
      address

## Addresses found in the DGEQ only

Civic numbers of the DGEQ on a street, absent from the RQA and from the property registry on that street. Not
used by the methodology for now: no address enters OSM from the DGEQ alone.

- [ ] Check by hand the 31 civic numbers of Les Îles-de-la-Madeleine (1023) found on 2026-11-25, none in OSM
      (e.g. 4 on Chemin de la Pointe-Basse, 3 on Chemin des Caps); none in Grosse-Île (1042) nor
      L'Île-d'Anticosti (98020). Compared by normalized street name without discriminator, a property
      registry range covering its civic numbers
- [ ] `dgeq_addresses` view: it joins a combined street by its single `dgeq_odonym_no_sequence`, but the DGEQ has
      several odonyms of the same name in a merged municipality (8 `route 199` in 1023), and the sections of a
      split street all have the same one. The addresses of the other DGEQ odonyms have no corrected nor
      normalized street name (1 447 of the 8 200 rows of 1023, on 21 street names). The address validation reads
      `dgeq_odonym_street_name` and is not affected; `fetch_dgeq_addresses` (`address_queries.rs`, CLI) filters
      on the normalized name and misses them
- [ ] Decide what to do with such an address: list it in the address validation as a candidate to check on
      imagery, report it to the RQA as missing, or ignore it
- [ ] Add the count of these addresses to the report of a municipality, which only counts the combined addresses in the DGEQ
- [ ] Correct `Methodology-StreetNames` (both languages): it says the DGEQ is used for some missing streets added
      by hand, but no combined street of the completed municipalities comes from the DGEQ alone

## `addr:city` of the addresses added to OSM

Rule of the methodologies since 2026-12-08: the discriminator of the street when it has one (RQRR, RQA,
Odonymie Québec or chosen by hand), otherwise the single Canada Post municipality name of its RQA postal code
(DGEQ postal codes), otherwise the official name of the municipality. A discriminator which is not a Canada Post
name of the address is shown as an error, its `addr:city` to choose by hand (`is_city_to_choose`). In Laval, always
the official name of the municipality, the former municipality being in `addr:suburb`.

- [ ] Postal codes with several Canada Post municipality names in the DGEQ: 180 of the 220 128 postal codes,
      for 201 560 RQA addresses (2026-12-08). Study them, then choose the `addr:city` of these addresses (the
      official name of the municipality for now, `osm_cities`)
- [ ] Discriminators that are not a locality: the RQRR has 97 distinct discriminators (2026-11-25), some of them
      a direction, a kilometre marker, a number or another street (`Nord`, `km 200`, `23`, `C-901`, `Secteur`,
      `Rang Saint-Esprit`, `Canton Lejeune`, `Lac Farrington`, `cuisine`), which would be written as `addr:city`
      (`osm_cities`). None among the combined streets of the completed municipalities. Decide which
      discriminators are a valid `addr:city` (a list, or a check against the place names) and use the name of
      the municipality for the others

## Municipalities with boroughs (arrondissements)

The boundaries are already imported: the `arrondissements` table (`importBoundaries.sh`, MRNF) has the 41 boroughs
of 8 municipalities, all with their polygon (2026-12-24): Montréal, Québec, Sherbrooke, Longueuil, Lévis, Saguenay,
Grenville-sur-la-Rouge and Métis-sur-Mer.

- [ ] Check the names of the boroughs without a boundary in OSM (2026-12-25) before adding them as `addr:borough`:
      MacNider (Métis-sur-Mer), Calumet and Grenville (Grenville-sur-la-Rouge)
- [ ] Validate the streets and the addresses of these municipalities one borough at a time
- [ ] While validating a borough, still detect the street names to split because they are also in another borough or
      former municipality (e.g. Montréal)

## Units of the addresses in OSM

The units are not added to OSM, as decided with the community (see `Methodology-Addresses.md`).

- [ ] Compare `building:flats` of the OSM building with the number of dwellings of the property registry
