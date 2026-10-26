# Street Names (Odonyms) Validation Methodology

This document describes how the street names of a Quebec municipality are validated across sources,
corrected in OpenStreetMap (OSM) and saved in `combined_streets`. The normalization rules themselves
(components, abbreviations, normalized key) are described in [Methodology.md](Methodology.md).
Addresses are validated afterwards, with their own methodology.

## Goal and principles

- **Final base**: OSM ways carry the complete and correct street names and tags. `combined_streets`
  is the registry of all validated odonyms of each municipality, linked to the keys of every source.
- **Matching key**: the normalized street name (see Methodology.md) links all the sources. It cannot
  be stored in OSM, so `combined_streets` keeps the link to the OSM ways in a join table.
- **Manual work only where needed**: everything that can be detected automatically is; the user
  decides only the ambiguous cases, in the web UI.
- **Traceability**: every decision is kept (validation table) so the method and its results can be
  described and reproduced in a scientific paper.

## Sources and their role

| Source                       | Role for street names                                                  |
| ---------------------------- | ---------------------------------------------------------------------- |
| RQRR (MTMD road network)     | Official name of each road segment, per side, with geometry            |
| Odonymie Québec (CTQ)        | Officialized and desofficialized odonyms, route numbers (`mtq_number`) |
| OSM                          | Current names in the map, unofficial names, geometry; corrected here   |
| Rôle foncier, DGEQ, ODA, RQA | Names used in addresses, to find odonyms missing from the road sources |
| Municipal boundaries (MRNF)  | Official `admin_level=8` boundaries, used to check the splits of ways  |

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
- **Typography**: `œ` in `name`, with the `oe` form in `alt_name`; when the way already has a
  different `alt_name`, it is flagged for the user to decide. Always the ASCII apostrophe `'`, never
  the typographic `’`, which older search engines do not handle.
- **No abbreviations** in any name tag (`St-`, `Ste-`, `Boul.`, `Ch.`, `Mgr`, ordinals in `ième`, etc.).
  The parser already detects the abbreviations listed in `rust/shared/src/config.rs`.
- **Different names on each side** (RQRR left/right names differ, e.g. La Pocatière): `name:left` and
  `name:right`, relative to the OSM way direction. The RQRR sides are relative to the RQRR
  digitization direction, so they are swapped when the OSM way is drawn the other way.
- **Unofficial names** present only in OSM are kept when legitimate, in the appropriate tag
  (`alt_name`, `loc_name`, `old_name`, `short_name`), case by case.
- **Desofficialized names** (Odonymie Québec) go to `old_name` when still known by the population.
- **Discriminator**: see open questions; no OSM tag is documented for it. The abbreviated
  discriminators of Odonymie Québec for the cities merged before the 2000s mergers
  (e.g. `1re Avenue (P.-a.-T.)`) are accepted as is: they are rare exceptions, not searched for.
- **Proposed and under construction streets** (`highway=proposed`/`construction`) are not modified:
  OSM contributors usually add them quickly.

### 2. Geometric matching of RQRR segments and OSM ways

A buffer around the RQRR segments and the OSM ways (geometry stored by the OSM streets import) gives:

- RQRR segments without an OSM way (missing roads in OSM);
- OSM ways split at the wrong place (a name change in RQRR inside one OSM way, or the opposite);
- names and alleys (`ruelles`) only in OSM: legitimate or not, decided case by case.

After a street name is corrected in OSM, its adjacent sidewalks and cycleways
(`footway=sidewalk`, separate `highway=cycleway`) must be updated as well.

### 3. Odonyms only in the address sources

Names found only in the Rôle foncier, DGEQ, ODA or Odonymie Québec are reviewed manually, with the
existing validation actions:

- **keep**: legitimate odonym, to add to OSM if the road exists;
- **ignore** (globally or for the municipality);
- **associate** with an odonym already combined (replace);
- **add as alternate**: the name becomes an `alt_name` of the combined street, and of the OSM way.

### 4. Splits at the municipal boundaries

OSM ways must be split exactly at the official `admin_level=8` boundaries (MRNF, maintained in OSM by
another community member). The tool checks that the node splitting a way at a boundary is on the
boundary (within a small tolerance), and lists the ways crossing a boundary without being split.

### 5. Bilingual municipalities

In some municipalities (e.g. Westmount, Mont-Royal), streets also have an English name. When an
official source gives the bilingual designation, all the streets of the municipality get `name`
(French by default), `name:fr` and `name:en`. See open questions: no such source is identified yet.

### 6. Saving the results

The validated odonyms are saved in `combined_streets`, with the presence of each source and their
keys (OSM way ids, RQRR segment ids, DGEQ odonym, etc.) in join tables, so the validation can be
replayed after each source import.

## Open questions and decisions to take

1. **Discriminator tag.** The OSM wiki documents no tag for it (no `Key:name:disambiguation`,
   taginfo: one use of `disambiguator` worldwide). Closest documented tag: `name:suffix`, for a part
   of the address that is not part of the street name (used for the directional suffixes in the US).
   Options:
    - `name:suffix=(Pointe-aux-Trembles)`: documented semantics, but probably not searchable;
    - a new key documented on the Quebec wiki page (e.g. `name:discriminator`);
    - the full odonym with the discriminator in a searchable tag (`official_name` or `alt_name`).
      Which name tags the search engines (Nominatim, Photon) index must be verified before choosing.
2. **Bilingual designation.** Odonymie Québec `linguistic_origin` is the origin of the specific part
   (e.g. "Anglais"), not a bilingual designation. Westmount has 1 officialized odonym in Odonymie
   Québec against 127 names in RQRR, and RQRR has a single (French generic) name per side. Another
   source (municipal by-laws, the Commission de toponymie) must be found.
3. **RQRR `sens_circulation` codes** 3 to 8: meaning to confirm with the MTMD (see TODO.md).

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

| Element                                              | Status                                                                                                                             |
| ---------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Normalized key, parsing, abbreviation expansion      | Done (`street_names.rs`, `config.rs`)                                                                                              |
| `œ` kept in the corrected name, `oe` when normalized | Done                                                                                                                               |
| Typographic apostrophe `’` replaced by `'`           | Not yet: kept in the corrected and normalized names, and the determinant is not recognized (`Rue de l’Œuvre`: specific `l’oeuvre`) |
| `oe` form added to `alt_name`, conflict flag         | Not yet                                                                                                                            |
| Validation actions (keep, replace, alternate…)       | Done in the CLI, web UI in progress                                                                                                |
| RQRR import and segment inspection in the UI         | Done                                                                                                                               |
| OSM streets download from the UI                     | In progress (geometry to add again)                                                                                                |
| RQRR in `combined_streets` (`is_in_rqrr`, name)      | Not yet                                                                                                                            |
| Join tables to the source keys (OSM way ids…)        | Not yet: source keys were removed (`2026_014/015`)                                                                                 |
| Geometric matching (buffer)                          | Not yet                                                                                                                            |
| Boundary split check                                 | Not yet                                                                                                                            |
| OSM edits from the UI                                | Not yet (links to the configured OSM editor only)                                                                                  |
