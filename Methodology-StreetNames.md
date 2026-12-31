# Street Names (Odonyms) Validation Methodology

[Version française](Methodology-StreetNames.fr.md)

This document describes how the street names of a Quebec municipality are parsed and normalized,
validated across sources, corrected in OpenStreetMap (OSM) and saved in `combined_streets`.
Addresses are validated afterwards, with their own methodology ([Methodology-Addresses.md](Methodology-Addresses.md)).

An **odonym** (French: _odonyme_) is the name of any thoroughfare (rue, avenue, rang, montée, ruelle,
route, autoroute, etc.); "street name" is used as its common synonym, and the code uses _street_.

## Goal and principles

- **Final base**: OSM ways carry the complete and correct street names and tags. `combined_streets`
  is the registry of all validated odonyms of each municipality, linked to the keys of every source.
- **Matching key**: the normalized street name (see below) links all the sources. It cannot
  be stored in OSM, so `combined_streets` keeps the link to the OSM ways in a join table.
- **Manual work only where needed**: everything that can be detected automatically is; the user
  decides only the ambiguous cases, in the web UI. A street whose normalized name is in RQRR, the
  property registry and OSM (perfect match) is added to `combined_streets` automatically
  (`REQUIRED_SOURCES`), unless one of its RQRR segments or OSM streets differs from the other source
  (missing discriminator, ends too far apart) and is not corrected or ignored, or unless it must be
  checked by the user first: RQRR segments of this name in several parts more than 100 m apart
  (`SPLIT_STREET_DISTANCE_METERS`, e.g. two streets of former municipalities without discriminator),
  or a RQRR discriminator while a source has the name without it; its presence in the other sources (Odonymie Québec, DGEQ, RQA) is recorded
  but not required. DGEQ is only used to find missing addresses, and ODA is not used, being still
  incomplete in Quebec.
- **Traceability**: every decision is kept (validation table) so the method and its results can be
  described and reproduced in a scientific paper.

## Street Name Components and Normalization

### Components of a Street Name

Street names in Quebec are parsed into several components to enable proper normalization and comparison:

- **Generic**: The type of street (e.g., "Rue", "Avenue", "Boulevard", "Chemin")
- **Specific**: The distinctive part of the street name (e.g., "Pins" for "Rue des Pins", "Laurier", "Saint-Laurent"). Some would include the determinant but we do not.
- **Determinant**: Articles or prepositions that may precede the specific part (e.g., "de la", "du", "des") Called "particule" (or "particule de liaison") in the Quebec government street naming and addressing guide, shown as "Particule" in the interface
- **Orientation**: Direction indicators that typically appear at the end (e.g., "Nord", "Sud", "Est", "Ouest", "Nord-Ouest" ...) also called direction
- **Discriminator**: Additional qualifiers to distinguish similar streets within a municipality (around parentheses)
- **Number**: For numbered streets (e.g., "1" in "1re Avenue", "100" in "100e Rue")
- **Number Suffix**: The suffix following a number (e.g., "e" in "100e", "re" in "1re")

### Examples

1. "Boulevard Saint-Laurent Nord"
    - Generic: "Boulevard"
    - Specific: "Saint-Laurent"
    - Determinant: none
    - Orientation: "Nord"
    - Number: none
    - Number Suffix: none

2. "Rue de la Montagne"
    - Generic: "Rue"
    - Specific: "Montagne"
    - Determinant: "de la"
    - Orientation: none
    - Number: none
    - Number Suffix: none

3. "100e Avenue Ouest"
    - Generic: "Avenue"
    - Specific: none
    - Determinant: none
    - Orientation: "Ouest"
    - Number: 100
    - Number Suffix: "e"

4. "Route 132"
    - Generic: "Route"
    - Specific: "132"
    - Determinant: none
    - Orientation: none
    - Number: none (Note: "132" is treated as specific, not as a number)
    - Number Suffix: none

### Special Cases

- **Numbered Streets**: Streets with numbers like "1re Avenue" or "100e Rue" are parsed with the number and suffix separated from the generic part.
- **Highways**: Roads like "Route 132" or "Autoroute 20" keep the number as part of the specific name.
- **Determinants with Numbers**: In cases like "Rang des 21", the number remains part of the specific name when preceded by a determinant.

### Normalization Process

Each street name component undergoes normalization:

- **Corrected**: Remove abbreviations like "st/ste" → "saint/e" and "ième" → "e"
- **Normalized**: Convert to lowercase, remove accents, standardize spacing and punctuation
- **Component-specific normalization**: Each component (generic, specific, determinant, orientation, discriminator) has its own normalized version

## Street Validation System

The validation interface (web UI) validates and consolidates street names across multiple data sources:

### Validation Actions

Users can choose from the following actions when resolving street name discrepancies:

- **Confirm**: Keep the street name as is as a separate entry
- **Replace**: Replace with a similar name found in other sources; the combined street of that name is then
  also in the sources of the replaced name (e.g. in the RQRR when only the replaced name is in the RQRR)
- **Add alternate**: Add as an alternate name to an existing street. As for a replacement, the street is one
  of the proposed similar names, or any other street of the municipality that is not ignored, searched by its
  name
- **Correct the name**: Enter by hand the right name, when no other source has it; the street is combined with
  it. The name of another combined street is refused: replace the street by it instead
- **Mark as errored**: Leave out a street whose name is to correct in its source, with the reason listed with it
- **Ignore**: Ignore the street name in this municipality only
- **Split**: Give a discriminator to each part of a street in several parts of the municipality (see
  Segments and sections)
- **Attach**: Give the RQRR segments of a street whose discriminator is wrong in the RQRR to the OSM street
  they lie along, whose `official_name` has the right one (see Segments and sections). The segments of a
  section whose discriminator entered at the split is wrong leave it for a section named as in OSM; a section
  left without segment is deleted
- **Postpone**: Leave a street in several parts to check later

A confirmation, a replacement, an alternate name, a correction, an error, a split and an attachment can be
undone: the street is then to check again. Undoing a confirmation deletes the combined street, with its combined
addresses, unless another street is replaced by it. Undoing a replacement or a correction removes from the street
of the other name the sources it had only from the undone name, or deletes this street when nothing else keeps it.

### Combined Street Records

The system maintains combined street records that include:

- **Source Information**: Tracks which data sources contain each street name
- **Source-Specific Names**: Preserves original names from each source
- **Parsed Components**: All normalized components for comparison
- **Validation History**: Tracks all validation decisions made
- **Alternative Names**: OSM alternative names and user-defined alternates

At each validation, and after each OSM download or decision on a difference, a street already combined gets
the sources its name is in and it lacked, e.g. OSM once its `official_name` is added there. Except when
a replacement or a correction is undone, a source is never removed from a combined street. The sections of a
split street keep the sources linked to them.

So that no street is lost between the sources and the combined streets, the report of a municipality counts
its RQRR road segments and its OSM streets by state, each one in a single state: excluded (unnamed, not a
street, ended), reported as no longer existing, combined without error, to correct, or left without combined
street nor error (street ignored, street waiting for its RQRR / OSM differences, postponed, name of another
street, place name, reported as missing from the RQRR). The names of those left out are listed, to review the
decisions behind them. A road segment or OSM street in none of these states is listed apart: it is an error
of the code, not of the data.

### Segments and sections

- **Segment**: a RQRR road segment, one row of the `road_segments` table, with a street name on each side.
- **Section**: one of the parts of a street name present several times in a municipality, i.e. all the
  road segments with the same discriminator, e.g. `Chemin des Buttes (Havre-Aubert)` and
  `Chemin des Buttes (Havre-aux-Maisons)` in Les Îles-de-la-Madeleine (1023). Each section has its own
  combined street record. Its segments are those with its RQRR name when the RQRR has the discriminator;
  when the discriminator was entered by hand to be proposed to the RQRR (street split in the interface),
  they are listed in `rqrr_segment_ids`. So are the segments with a wrong discriminator in the RQRR
  attached to an OSM street (e.g. segments of `Boulevard Dagenais (Fabreville) Ouest` in Vimont, Laval
  (65005), attached to `Boulevard Dagenais Ouest (Vimont)`): those lying entirely within 20 m of the OSM
  ways of this `official_name`. The street they come from keeps its other segments.

## Sources and their role

| Source                       | Role for street names                                                  |
| ---------------------------- | ---------------------------------------------------------------------- |
| RQRR (MTMD road network)     | Official name of each road segment, per side, with geometry            |
| Odonymie Québec (CTQ)        | Officialized and desofficialized odonyms, route numbers (`mtq_number`) |
| Toponymie Québec (CTQ)       | Former municipality names, spelling of the discriminators to propose   |
| OSM                          | Current names in the map, unofficial names, geometry; corrected here   |
| Rôle foncier, DGEQ, ODA, RQA | Names used in addresses, to find odonyms missing from the road sources |
| Municipal boundaries (MRNF)  | Official `admin_level=8` boundaries, used to check the splits of ways  |

**Unnamed RQRR segments.** RQRR names the private roads and highway interchange ramps `Voie`, without
a specific part (17 773 segments in 625 municipalities in 2026). The segments named `Voie` on both
sides stay in the RQRR table but are excluded from the map and from every analysis
(`RQRR_UNNAMED_ODONYMS` in `rust/shared/src/config/rqrr.rs`); a segment with a real name on one side is
kept. Rarer generic-only names (`Chemin Privé`, `Rue Privée`, `Rue Sans Nom`, etc., 2 to 39 segments
each) may be real names and are checked case by case. Odonymie Québec has no such placeholder: all its
2026 official and desofficialized odonyms have a specific part, `Voie` alone is never official, and the
names containing `Sans Nom`, `Privé` or `Voie` are real names (`Lac-Sans-Nom, Chemin du`,
`Privé, Chemin des` in Sainte-Hedwidge, `Voie, Rue de la` in Lévis).

**RQRR ferry links.** The 99 segments classified `Liaison maritime` (`classification_routiere`) are not
streets: like the unnamed segments, they stay in the RQRR table but are excluded from the map and from
every analysis (`RQRR_EXCLUDED_CLASSIFICATIONS` in `rust/shared/src/config/rqrr.rs`).

**RQRR places.** The RQRR segments with `caracteristique_route` `Virtuel` (1 742 in 313 municipalities in
2026, about 5 m long) have no road: they anchor the addresses of a place (an island, a lake, a club, a
township...) or of a street without a road. A side whose name has no street generic names a place (e.g.
`Île Morton`, `Lac à Jules`; `Chemin Adam` stays a street; `RQRR_VIRTUAL_CHARACTERISTIC` in
`rust/shared/src/config/rqrr.rs`). A place needs no OSM street and none is created in OSM: it matches
when an OSM place of the same name (`name` or `official_name`, tagged `place`, `natural`, `water`,
`waterway`, `leisure` or `tourism`) lies within the tolerance, e.g. the island `place=islet` containing
it, and differs otherwise. This OSM place is the OSM source of the name; the property registry is not
required for a place, but is recorded when it has the name. The OSM places are only downloaded with the OSM data within the map bounds, a
whole municipality having too many; the addresses of a place will use it as `addr:place`.

**RQRR corrections reported to the ministry.** A RQRR segment that no longer exists (e.g. the end of
a street eroded by the shore), whose geometry is to correct or whose discriminator is missing (e.g. a
section of a street in several parts, the discriminator being given in the note) or differs from the
Odonymie Québec one (e.g. `Havre-Aubert` for `Île de Havre-Aubert`), or whose odonym is not a standard
street name or is wrong (e.g. `Le 47` for `Route Transanticostienne`), or which has the name of another street
than its own (e.g. `Rue les Érables` on a segment of `Chemin de l'Île-Roussin`, the name being given in the note), and an OSM street missing from the RQRR
(its OSM geometry giving the segment to add), are reported from the map, with a note
(`reported_differences` table of the RQRR schema). Unlike an ignored difference, which accepts a
difference with OSM, a report is an error of the RQRR. A reported segment or street is no longer
compared with the other source, until its geometry changes in a new import. An OSM street lying entirely
within the tolerance of the RQRR segments reported for having the name of another street does not differ
either: its name is the right one. When the RQRR name of such a segment is not combined, selecting the
segment proposes the streets to replace this name by, which adds the RQRR to the street of the right name. Nor does a segment or a street within 100 m of an ignored or reported one of
the same street, in either source: one decision covers the pieces of the same difference, e.g. the OSM
streets of a reconfigured intersection once its RQRR segments are reported for their geometry (an OSM
street missing its discriminator still differs). A difference is one of the street, not of a source: the
segments and the OSM streets of the same name within the tolerance of a differing one of the other source
differ with it, e.g. the RQRR segments of a street rebuilt elsewhere, which lie along its OSM street drawn as it
is now and are then the ones to correct. The reports of a
municipality are exported as GeoJSON, with the RQRR `identifiant_unique_reseau_routier` or the OSM
`osm_id`, the odonyms, the kind of correction and the note. The reports of the same source, kind, note
and street name whose geometries touch are one correction, e.g. the segments of a road cut at each
bridge: they have the same `intervention` number in the export, and count once in the report of the
municipality. On the map, a shift-click adds a segment or
street of the same source to the selected one, and the action chosen in the menu is saved for all of
them once grouped; selecting later one of them selects again the others of its correction, or those ignored with it
(same street name, touching geometries). A shift-click only changes the selection, and no action can
be chosen until it is grouped: the menu of a right-click on one of the selected segments or streets makes
them a group and gives all of them the action already saved for the first selected one (« Grouper les
segments et les actions associées »). On a group, this menu removes the one under the click from the group
with this action, kept by the others (« Retirer du groupe »), or removes this action from all of them
(« Supprimer le groupe de segments et les actions associées »). The same menu of the selected street
ignores its difference, reports it, or both (e.g. a geometry difference accepted and a discriminator
to correct), and also records an OSM street to correct in OSM (`osm_fix`, not
exported), to share the OSM edits between people or over time. It also postpones a difference
(`postponed`, not exported), e.g. a street proposed or under construction that only one source has: the
difference comes back after a year, or when the geometry changes. A RQRR street whose segments are all
postponed is not combined: it is listed apart (« Postponed ») until then, and is not a street to correct. An OSM street whose name differs can
also be kept as is (e.g. a usual name), without reporting it as missing from the RQRR. A missing
discriminator cannot be ignored: an OSM street near a RQRR segment of the same name with a
discriminator differs until its `official_name` is added, even when its difference was ignored.
The names must be spelled exactly the same (case, accents, `œ`). The RQRR name is spelled as the corrected
name of its combined street when they differ only by their spelling (e.g. `Rue des Œillets` of Odonymie
Québec for the RQRR `Rue des Oeillets`): an OSM `name` with `oe` then differs.

**Complete streets.** A combined street is complete when it is in the RQRR and in OSM without difference
between them, and is neither ignored nor in error. A street in only one of the two is complete once its
absence from the other is accepted: the differences of all its OSM streets, or of all its RQRR segments,
are ignored or reported to the ministry (an OSM street to correct in OSM and a postponed difference are not). It is to validate again
when the geometry of one of them changes, or when another segment or street gets its name. A report
counts for one year: the source may have been corrected since, so the street is then to validate again
and is no longer checked as reported in the lists, until it is reported again. Only the addresses of a
complete street are compared with OSM.

**Odonymie Québec corrections reported to the Commission de toponymie.** An Odonymie Québec odonym
without the discriminator of the RQRR streets of this name (e.g. `Chemin de Gros-Cap` for
`Chemin de Gros-Cap (Cap-aux-Meules)`) makes these streets to check. It is reported with a note from
the list of the streets to check (`reported_differences` table of the Odonymie Québec schema), and the
reports of a municipality are exported as GeoJSON with the geometry of the RQRR road segments.

**RQA linked to RQRR.** Each current RQA address gives its RQRR road segment
(`identifiant_reseau_routier`, with its side `cote_route`) and the Odonymie Québec sequence of its odonym
(`seqodo`, also in RQRR `seqodo_gauche`/`seqodo_droite`). Checked in 2026 on the 5 328 065 current RQA
addresses: 5 325 597 (99.95 %) have a segment, and all of these segments exist in the RQRR; 5 318 288 have
the `seqodo` of their segment and 5 318 131 its name. Of the 115 368 distinct RQA names of a municipality,
115 364 are also RQRR names of the same municipality (the 4 others: `Rue Saint-Patrice Sud` in 21025,
`Rue Alexandre-Dion` in 22005, `Avenue Mcclusckey` in 28053, `Rue du Gaway` in 72015). The RQA
addresses of a split street section are therefore those on its RQRR segments (`rqrr_segment_ids`), with
no distance computation, when the RQA name has no discriminator, or the wrong one of the RQRR name of the
section (segments attached to an OSM street).

## Steps

### 1. OSM names against RQRR and Odonymie Québec

For each OSM way matched to RQRR segments (step 2 gives the matching):

- `name` is the **current (common) name**, the one used on signs and by the population.
  The official name goes to `official_name` when it differs.
- **Route numbers**: when the RQRR official name is a route (e.g. `Route 344`), the number goes to
  `ref`. If the municipality uses another name for that part, it is the `name` and the route goes to
  `official_name` (e.g. `name=Boulevard Céline-Dion`, `official_name=Route 344`, `ref=344`).
  Otherwise the route is also the `name` (e.g. the outskirts of a village main street, named
  `Route 132` before it becomes `Rue Principale` in the centre: `name=Route 132`, `ref=132`).
- **Unnamed ways**: roundabouts and some ramps (to highways or between multi-lane boulevards)
  normally have no name.
- **Typography**: `œ` in `name` where the official odonym has it (`Rue du Sacré-Cœur`), without an
  `oe` form in `alt_name`: Nominatim and Photon find the name written either way. A `name` with `oe`
  is corrected. Always the ASCII apostrophe `'`, never the typographic `’`, which older search
  engines do not handle.
- **No abbreviations** in any name tag (`St-`, `Ste-`, `Boul.`, `Ch.`, `Mgr`, etc.).
  The parser already detects the abbreviations listed in `rust/shared/src/config/street_names.rs`.
- **Numbered streets** are the only exception: their ordinal is always abbreviated, `1re`, `2e`, `3e`,
  `100e`, never `1ère`, `1ière`, `2ième` or `2ème` (e.g. `1re Avenue`, `2e Rue`).
- **Different names on each side** (RQRR left/right names differ, e.g. La Pocatière): `name:left` and
  `name:right`, relative to the OSM way direction. The RQRR sides are relative to the RQRR
  digitization direction, so they are swapped when the OSM way is drawn the other way.
- **Parentheses** only separate the discriminator from the name of a street, last in the name. The known
  discriminators of a municipality are those of the RQRR and of the RQA (`discriminant_odonyme`), of the OSM
  official names and of the sections split by hand. A name of any source with other parentheses, e.g.
  `Canton Cloridorme (Non-divisée)` (RQRR, RQA), an abbreviated discriminator, `Rue Beaudoin (P.-a.-T.)`
  (Odonymie Québec, DGEQ), a route number, `LAURENTIDES (A-15)` (property registry), or an OSM `name`,
  `Desserte est Chomedey (A-13)`, is invalid: the UI says so, never combines it by itself and does not let it
  be confirmed as it is. It is combined with the right name of another source, corrected in its source,
  ignored or postponed. A combined street with such parentheses cannot be saved.
- **Different discriminators on each side** (same RQRR name with another discriminator on the left and on the
  right, e.g. `Boulevard des Laurentides (Chomedey)` and `Boulevard des Laurentides (Vimont)` in Laval
  (65005)): `official_name:left` and `official_name:right`, relative to the OSM way direction, with both
  names in `official_name` as a `;` list, left side first, for the data consumers not reading the side tags
  (the delimiter preferred in the United States for `name`, see
  [Key:name:left](https://wiki.openstreetmap.org/wiki/Key:name:left)), and the `name` without discriminator.
  The three tags are required and must agree: otherwise the street has no official name and differs from the
  RQRR, and the UI says that its tags do not agree (`official_names_disagree`). The comparison takes a name per side (`official_name:<side>`, else `name:<side>`, else
  `official_name`, else `name`) and does not tell the sides apart. The correction from the UI saves the three
  tags, the sides following the direction of the OSM way, only for a way ending within 20 m
  (`ENDPOINT_GAP_TOLERANCE_METERS`) of the end of the road segments with these two discriminators; a way going
  beyond is to split in OSM first, its tags being listed to copy.
- **Unofficial names** present only in OSM are kept when legitimate, in the appropriate tag
  (`alt_name`, `loc_name`, `old_name`, `short_name`), case by case.
- **Desofficialized names** (Odonymie Québec) go to `old_name` when still known by the population.
  TODO: how to decide that a name is still known, and whether `old_name` is the right tag, is still to
  be discussed with the Quebec OSM community.
- **Discriminator**: never in `name`, which stays the name on the signs. The full RQRR odonym with
  its discriminator goes to `official_name`, as any official name differing from `name`
  (e.g. `name=Boulevard des Laurentides`, `official_name=Boulevard des Laurentides (Chomedey)`). The
  import matches the RQRR name with `official_name` when present, otherwise with `name`, as does the
  validation. The sources without discriminators (property registry, DGEQ, Statistics Canada ODA)
  only have the name without it: for a RQRR street with a discriminator, their street of the same name
  counts for each RQRR street, and their addresses are linked to the nearest one, or, along a segment with
  another discriminator on each side, to the one of their side. An OSM street is linked to the one its
  `official_name` names, otherwise to the nearest one; these links are computed again after each OSM download. Every
  discriminator goes to OSM, whether it comes from the RQRR, the RQA or Odonymie Québec, or was chosen by hand
  in this project to be proposed to the RQRR: in parentheses in the `official_name` of the street, and in the
  `addr:city` of the addresses of this street. The address of a street without discriminator has the official
  name of its municipality in `addr:city`. In Laval, every address has it, its former municipality being in
  `addr:suburb` (see [Methodology-Addresses.md](Methodology-Addresses.md)). The homogenized name is not stored in OSM: it is computed from `name` by the
  parser, so a parser change must be checked against the saved keys (see open questions). The abbreviated
  discriminators of Odonymie Québec for the cities merged before the 2000s mergers follow the same
  rule: the discriminator goes to `official_name` without being expanded, and is removed from `name`
  (e.g. `name=1re Avenue`, `official_name=1re Avenue (P.-a.-T.)`). They are rare exceptions, not
  searched for.
- **Proposed and under construction streets** (`highway=proposed`/`construction`) are not modified:
  OSM contributors usually add them quickly.

### 2. Geometric matching of RQRR segments and OSM ways

A buffer around the RQRR segments and the OSM ways (geometry stored by the OSM streets import) gives:

- RQRR segments without an OSM way (missing roads in OSM);
- OSM ways split at the wrong place (a name change in RQRR inside one OSM way, or the opposite);
- names and alleys (`ruelles`) only in OSM: legitimate or not, decided case by case.

**Street ends.** A buffer never contains the other source completely, since the alignments of RQRR
and OSM often differ by a few meters. The ends of each street are therefore compared instead: for
each source, the segments of a street (same normalized key, RQRR names without discriminator) are
merged, and its ends are the merged line ends that are not junctions, so a street with branches has
more than two ends. Each end farther than 20 m (`ENDPOINT_GAP_TOLERANCE_METERS`) from the nearest end
of the same street in the other source is listed in the UI ("Extrémités RQRR / OSM"), largest
distance first, for a manual check or a correction in OSM: a street longer or shorter in one source,
or a name changing at another place. The streets are compared whole, without clipping at the
municipal boundary, and only those present in both sources (the differing names are step 1). The streets with a discriminator in RQRR
are skipped: the homonymous streets of the former municipalities share the same key without their
discriminator, and the discriminators are validated separately. The
comparison is computed on demand (about 0.2 s for Westmount, 30 s for Montréal); dual carriageways
and highway ramps give expected gaps. Each gap shows the name of the street of the other source at
the end when it differs (often a name difference rather than a geometric one), and, when the nearest
end is more than 50 m away, points to the closest point of the same street instead of that end.

After a street name is corrected in OSM, its adjacent sidewalks and cycleways
(`footway=sidewalk`, separate `highway=cycleway`) must be updated as well.

### 3. Odonyms only in the address sources

The Rôle foncier names are sometimes spelled differently. A Rôle foncier name in no other source counts
for the street of the other sources that it matches, when only one street matches:

- same homogenized name once the hyphens are replaced by spaces (e.g. `Chemin de LA-GRAVEL-POINT` for
  `Chemin de la Gravel Point`), and the number of a numbered street put before its generic (e.g.
  `AVENUE 13e` for `13e Avenue`, never for `13e Rue`). A number without suffix after a generic stays a
  specific in its name, as `Route 132`, but is compared the same way (`Rang 2` for `2e Rang`). Both orders of the same name in the Rôle foncier count for the same street;
- otherwise, a RQRR or OSM street within 100 m of its units, with the same generic and a specific at
  least 80 % similar, without hyphens and determinants (e.g. `Chemin PATTON` for `Chemin des Patton`).

The homogenized names are unchanged. The Rôle foncier has only addresses: its units follow these
matches everywhere (addresses of the combined street, sections of a split street, points on the map).

A name found only in Odonymie Québec is shown as ignored, without saving anything: once the street is
in RQRR or RQA, the validation combines the Odonymie Québec name with it. Names found only in the Rôle
foncier, DGEQ or ODA, or in Odonymie Québec with one of them, are reviewed manually, with the existing
validation actions:

- **keep**: legitimate odonym, to add to OSM if the road exists;
- **ignore** (for the municipality);
- **associate** with an odonym already combined (replace);
- **add as alternate**: the name becomes an `alt_name` of the combined street, and of the OSM way.

A replacement, alternate name or correction can be undone from the list of the replaced or corrected
streets, or from the details of its target street in the left panel: the street is to check again.

### 4. Splits at the municipal boundaries

OSM ways must be split exactly at the official `admin_level=8` boundaries (MRNF, maintained in OSM by
another community member). The tool checks that the node splitting a way at a boundary is on the
boundary (within a small tolerance), and lists the ways crossing a boundary without being split.
Every crossing way must be split, so that after the validation the only badly split ways are those of
new changesets, easy to fix one by one.

The OSM streets and entrance addresses are downloaded by the municipal boundaries of our database
(Données Québec), not by the OSM `admin_level=8` relations, which are not all corrected yet, in the UI
and in the `import-osm` CLI. A way crossing a boundary is stored in the municipality containing at
least half of its length. This must not happen anymore once the crossing ways are split in OSM.

The OSM streets table is a temporary, read-only snapshot of OSM: it is only replaced by a new
download (UI button or CLI), never edited locally. Every correction is made in OSM, then downloaded
again.

### 5. Bilingual municipalities

In some municipalities (e.g. Westmount, Mont-Royal), streets also have an English name. The
municipalities and arrondissements recognized under
[article 29.1](https://toponymie.gouv.qc.ca/ct/toponymie-municipale/municipalites-arrondissements/article-29-1.aspx)
of the Charte de la langue française are stored in the `territoires_bilingues` table (filled by its
migration, with the MRCs of the list) and shown by the validator when they are selected. Their
streets get `name` (French by default), `name:fr` and `name:en`. See open questions: the source of
the English name of each street is not identified yet.

### 6. Saving the results

The validated odonyms are saved in `combined_streets`, with the presence of each source and their
keys (OSM way ids, RQRR segment ids, DGEQ odonym, etc.) in join tables, so the validation can be
replayed after each source import.

## Open questions and decisions to take

1. **Discriminator tag.** The OSM wiki documents no tag for it (no `Key:name:disambiguation`,
   taginfo: one use of `disambiguator` worldwide).
   [`official_name`](https://wiki.openstreetmap.org/wiki/Key:official_name) is chosen (see step 1):
   the RQRR odonym with its discriminator is the official name of the street, and the tag already
   holds the official name differing from `name` (e.g. a route). It is preferred to
   [`ref_name`](https://wiki.openstreetmap.org/wiki/Key:ref_name) (name in an external system, status
   undefined, mostly used for public transport stops), `name:suffix` (documented for the directional
   suffixes in the US) or a new key. A street whose usual name differs from the official odonym has
   only one `official_name`, the RQRR odonym with its discriminator. The usage will be documented on the Quebec wiki page, with the two municipalities of Les Îles-de-la-Madeleine as
   examples.
2. **Stability of the homogenized keys.** The keys linking the OSM streets to the database are
   computed by the parser: a change of the parser or of `rust/shared/src/config/street_names.rs` can change keys
   and break these links. A tool must detect the changed keys before such a change is merged.
3. **English street names of the article 29.1 territories.** Odonymie Québec `linguistic_origin` is the origin of the specific part
   (e.g. "Anglais"), not a bilingual designation. Westmount has 1 officialized odonym in Odonymie
   Québec against 127 names in RQRR, and RQRR has a single (French generic) name per side. Another
   source (municipal by-laws, the Commission de toponymie) must be found.
4. **RQRR `sens_circulation` codes** 3 to 8: meaning to confirm with the MTMD (see TODO.md).

## Other cases to cover

- `noname=yes` on the OSM ways whose RQRR segment has no name (except the unnamed ways above).
- Bridges and tunnels: `name` of the road, `bridge:name`/`tunnel:name` for the structure.
- Dual carriageways: the name is on every carriageway way.
- Changesets `source` tag (to finalize): RQRR, RQA, Rôle d'évaluation foncière and Chaire Mobilité
  (`combined_streets` and `combined_addresses`); Odonymie Québec is used for validation only, without
  direct import; DGEQ only for some missing streets, added manually.
- Addresses phase: the addresses are linked to `combined_streets`, so their `addr:street` follows
  the validated names.

## Implementation status

| Element                                              | Status                                             |
| ---------------------------------------------------- | -------------------------------------------------- |
| Normalized key, parsing, abbreviation expansion      | Done (`street_names.rs`, `config/street_names.rs`) |
| `œ` kept in the corrected name, `oe` when normalized | Done (Odonymie Québec, then `ligate_oe`)           |
| Typographic apostrophe `’` replaced by `'`           | Done                                               |
| Validation actions (keep, replace, alternate…)       | Done in the web UI; missing ones in `TODO.md`      |
| RQRR import and segment inspection in the UI         | Done                                               |
| OSM streets download from the UI                     | In progress (geometry to add again)                |
| RQRR in `combined_streets` (`is_in_rqrr`, name)      | Done                                               |
| Join tables to the source keys (OSM way ids…)        | Not yet: source keys were removed (`2026_014/015`) |
| Street ends compared between RQRR and OSM            | Done (side panel list and map markers)             |
| Geometric matching (buffer)                          | Not yet                                            |
| Boundary split check                                 | Not yet                                            |
| OSM edits from the UI                                | Not yet (links to the configured OSM editor only)  |
