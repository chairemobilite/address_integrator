# Address Normalization Methodology for Quebec Province

[Version française](Methodology-Addresses.fr.md)

The street names (components, normalization, validation across the sources and correction in
OpenStreetMap) are described in [Methodology-StreetNames.md](Methodology-StreetNames.md).

## Data Sources Overview

### Primary Sources

1. **DGEQ (Directeur général des élections)**
   Contains all residential and non-residential addresses no matter if there is an elector residing there or not, with unique unit/apartment numbers, civic number, street name, postal code, municipality code and postal municipality name (could differ from official municipality name). Not yet publicly available.

2. **Rôle foncier (Property Registry)**
   Sourced from Données ouvertes Québec, the enhanced version by Chaire Mobilité, Polytechnique Montréal provides property-level address data stored in PostGIS and is required.

3. **Référentiel québécois des adresses (RQA)**
   Official provincial address-point database (MRNF), monthly GPKG/CSV flat file. Stored in PostGIS. Replaces the former Adresses Québec / GéoBâti source.

4. **OpenStreetMap**
   Streets and addresses are imported from OSM using overpass API.
   Only addresses added on entrances are imported. Any other address node/polygon is ignored for now. TODO: add other address nodes/polygons and aggregate POIs to nearest entrance (entrance=yes|home|shop|main)

5. **Municipality Reference Data**
    - List of municipalities with corresponding codes and names stored in PostGIS by Chaire Mobilité, Polytechnique Montréal
    - Essential for maintaining unique addresses within municipal boundaries
    - Addresses can repeat across municipalities but must have different postal codes

6. **Canada Post API**
    - Provides postal address validation and verification services
    - Helps maintain consistency and relation with national postal standards
    - Note that postal (include postal code) and civic addresses (do not include postal code) may differ, though relatively rare

7. **Toponymie Québec Odonyms**
    - Official street name database (official odonyms) including municipality codes (some municipalities can choose different street names though, like Boulevard Céline Dion in Charlemagne, which Quebec government does not recognize because Céline Dion is still alive, so the official name would be Route 344). Desofficialized odonyms are also imported for validation.
    - Stored in PostGIS database

8. **Statistics Canada addresses**
    - All addresses in Canada should be present, but no analysis of data quality/standards has been done with this data source. TODO: analyse and integrate this data

## Key Considerations

### Address Uniqueness Rules and Formatting

- Addresses must be unique within each municipality (unit/apartment number, civic number, street name, including orientation, also called direction: North/South/East/West or North-East/... and street type (Rue, Allée, Avenue, etc.)). However, because of municipal fusions, this is not always the case, especially in the case of the city of Montreal, Laval, Longueuil, and Quebec City. In these case, the borough name, or old city name must also be used to distinguish between addresses.
- Civic addresses may have suffixes (usually letters, like 123A, rue des Cascades) where A is the suffix and 123 is the civic number. Unit numbers appear before the civic number (100-123 rue des Cascades) where 100 is the unit number and 123 is the civic number (this is the default Canada Post formatting). Units may have suffixes too, like 100A-123, rue des Cascades.
- A civic suffix is a letter, written right after the civic number (123A), or a fraction: ½ is written right after the civic number (123½), 1/2 after a space (123 1/2). In the RQA `numero_municipal_suffixe`:
    - A number is a unit: some RQA addresses have their unit in the suffix (38 and 1 for unit 1 of 38 Chemin Park in Grosse-Île, which would read 381). They are combined as units.
    - Anything else (e.g. B6, shown after a space: 123 B6) is invalid: the property registry address with this civic number is not combined until the RQA address is put by hand in the unit or the suffix, or postponed.
- Only the property registry units of the `pr_used_units` view are used by the address validation, with the filter of the property registry layer of the Chaire Mobilité: not ignored (`is_ignored`), not of the use codes 4215 and 4111, and with a building value, flats, or a use code from 1000 to 4499 or 4700 to 7999. The others, such as a building under construction (it gets its address in a next property registry), are considered missing from the property registry.
- The RQA assessment unit (`matricule_unite_evaluation`, `Inconnu` read as none) is the end of the property registry unit `id_provinc`, after its municipality code; the property registry groups the units of the unorganized territories of a MRC under a `NRxxx` code, and gives them no municipality: they get the municipality boundary (unorganized territory or municipality) containing them. A RQA address and a property registry unit are linked by this matricule in the same municipality. A RQA address is matched first with the address of this unit at the same civic number and suffix, whatever the street name in the property registry; a property registry address whose civic number is not in the RQA on its own street uses the street of the RQA addresses of its unit at this civic number (street spelled differently, or street in sections without a link).
- RQA units are combined on the property registry point only when they share it (`Étalement Vertical` or no unit type). A unit with its own point (`Étalement Horizontal`, e.g. row houses) stays a combined address at its RQA point.
- Differences with the MRNF addressing guide (Bonnes pratiques d'adressage): the civic suffix is glued to the number (55A, not 55 A), ½ is kept as the Unicode character and glued (38½), double letter suffixes (55AA) are invalid for now, the discriminator is in parentheses instead of brackets (Rue Principale (Fatima)), and the orientation is a separate component instead of part of the specific.
- A property registry address whose civic letters are numbers is a range of units (38, letters 1 to 3: units 1 to 3 of 38), combined with the RQA units at this civic number. The units of the range not in the RQA at this civic number (2-38 when the RQA has 1-38 and 3-38) are shown in the address validation; those in OSM (addr:unit) are combined addresses, OSM being the source of truth.
- A current RQA address without property registry address with its civic number on its street, nor property registry unit with this civic number linked by its matricule (e.g. a park), is shown as not combined at its RQA point in the address validation, to ignore, postpone or report, or to accept: it is then a combined address at its RQA point, without the property registry as source. Accepted with a civic suffix of one letter and no unit (1B), it is a combined address with its suffix, in OSM with its suffix in the housenumber, whatever the other RQA addresses at its civic number (1A is another address, with its own decision). Each unit of its civic number is a RQA address with its own decision: the decision on one can be given to the others on its point at once. One on a vacant lot (RQA category TEVA) whose civic number is not on its street in OSM either is ignored automatically, without a saved decision: no source has a building for it. A decision taken by hand comes first.
- When several property registry units have the same civic number on a street (e.g. a house and a campground on the same lot, 87 Chemin du Rivage), the RQA addresses with this civic number are combined with their own unit only: the unit of their matricule (`matricule_unite_evaluation`, the end of the `id_provinc` of the unit). A unit whose matricule is none of them, while another unit has one, is not combined: the RQA lacks its address. It can be kept by hand, which reports it to the RQA, but not ignored (its civic number would be ignored on its street for the other unit too). The rule applies only when every RQA address with this civic number on the street has a matricule and one of them is the one of such a unit: the RQA has no matricule for a third of its addresses, and keeps those of a previous roll in some municipalities.
- A property registry address whose unit point is closer to another OSM street, while its RQA point is closest to the street of the address, is not combined: the point of the unit is on the wrong lot, to correct in the property registry: once its RQA point is accepted by hand, it is combined and the unit is reported to the corrected property registry of the Chaire Mobilité with the RQA point. The other way round, the RQA point is on the wrong lot: the address is combined on the point of the unit, with a warning, the RQA point to report. Both only when the two points are more than 10 m apart: closer, they are on the same lot near a corner.
- A property registry street name without discriminator matching homonym streets of the municipality (Rue Cherrier (Montréal) and Rue Cherrier (L'Île-Bizard)) is on the one whose RQRR road segments are the closest to the point of the unit: the same civic number on another homonym street is another address. Distances to the streets, not to the RQA points, so that a house far from its road in the country stays on it.
- The sections of a split street whose discriminator is only proposed to the RQRR (see [Methodology-StreetNames.md](Methodology-StreetNames.md)) have the same street name in the RQA. A RQA address without discriminator is on the section having its road segment (`rqrr_segment_ids`), and its street name is compared with the discriminator of this section in parentheses (Chemin Central (Cap-aux-Meules)), as the RQA writes its own discriminators: the same civic number on two sections is two addresses, each compared with the OSM address of its section (`official_name` of the OSM street). The discriminator is not in the `addr:street` of the address added to OSM, and its `addr:city` stays the postal municipality name.
- A property registry address whose civic number is far from those of the RQA addresses of its street around the point of its unit (none close among at least two), its RQA address being farther on the street, is not combined: its street name, civic number or point is wrong in the property registry (e.g. 5703 Boulevard Rosemont on the corner of Rue De Normanville, whose neighbours on Boulevard Rosemont are 1274 and 1276). Another street around the point having a close civic number of the same parity is suggested as its street. Its civic number can be accepted by hand: it is then combined. Otherwise, its error can be reported to the MAMH, which produces the property registry, with its other decision (e.g. postponed until the unit changes in the property registry): only the reported errors are exported (« Exporter les signalements MAMH »), with the reason of the decision.
- A property registry address which is a range on a single civic number from the address without civic suffix to the one with a civic suffix of one letter (79 à 79A) is the address without suffix, combined with the RQA address at its civic number; the address with the suffix is a distinct address, combined on its own when the RQA has it.
- A property registry civic number range without civic letters nor unit (7 to 19) is a combined address at the point of its unit for each civic number of the range with the parity of its start in the RQA (7 and 9; the even and odd numbers are on each side of the street, in distinct ranges, in almost every case), except the civic numbers of other units on the same street (e.g. a neighbouring lot), not on another homonym street (see above). The others in the DGEQ or OSM (13, 15) and the bounds of the range (19) are listed with checkboxes in the address validation: a checked one is kept as a combined address and reported to the RQA as a missing address. Ranges with civic letters or units, very long ranges, and civic numbers of a range with a civic suffix or units in the RQA or the DGEQ are only shown with a warning for now (TODO). A civic number of the range in OSM is shown on the point of its OSM address, the property registry having a single point for the range and each civic number its own door: the civic numbers of the range are then distinct points, each with its own RQA, DGEQ and OSM addresses.
- Corrections to report to the RQA (numeric or invalid suffix, units of a property registry range missing in the RQA) are only exported from the address validation (« Exporter les signalements RQA ») when « À signaler au RQA » is chosen by hand on the address, with the other decision and its reason.
- Decisions on the addresses not combined automatically (`combined_address_decisions` table), each with an optional reason. A property registry address can be postponed. A RQA address with an invalid civic suffix can also be put in the unit or the suffix. A postponed address is to validate again later, when the data changes: under construction, or not yet in the official data (e.g. missing from the RQA). The version of its source is saved with the decision (modification date of the RQA address, fingerprint of the property registry unit and its addresses): once it changes, a postponed address still not combined is listed again as not combined, to validate again, with the reason of the postponement. An address can also be ignored (not to combine, e.g. a lot without a building): its civic number is then ignored on its street in every source, with any civic suffix or unit, whatever the source address it was ignored on (`combined_ignored_addresses` table). An ignored address may become a real address later (e.g. a vacant lot built since): a fingerprint of its addresses in each source (property registry, RQA, DGEQ and OSM) is saved with it, made of the fields describing the address and of the dates of a change on the ground (year the unit entered the roll, construction year of its building, date the RQA address came into effect), not of the dates of a change of the data. Once the fingerprint of any source differs, or a source gets or loses the address, the ignored address is listed again as not combined, to validate again, with its reason and the sources which changed. Ignored and postponed addresses, and those only reported (to the RQA or the MAMH), are no longer listed as not combined nor shown on the map, and are listed apart with a button to cancel the decision. The address validation of a municipality is complete when none of its addresses is left not combined, without decision and not reported: the UI checks it on demand in the whole municipality, whatever the map view.
- The units of a combined address on its point are compared with OSM: each one must be in the `addr:unit` of an OSM address with its civic number on its street, on one node per unit or in a list on a node (`1;2`). Otherwise the address is to complete in OSM, with its missing units; when OSM has none of them, their list is one of the tags to add to its OSM address.
- The OSM address of a combined address which differs from it (address tags, point farther than the tolerance, other section of the street) can be accepted as it is by hand, e.g. an `addr:city` checked by hand for an address without RQA postal code: the address is then in OSM, whatever the difference. A fingerprint of the OSM address (its tags and point) is saved with the decision: once the OSM address changes, it is compared with the combined address again. This decision is kept with the other decision of the address. Several OSM points with the same address are still to correct in OSM.
- There are two street address formatting (we do not deal with rural addresses, postal boxes and military personnel addresses):
    - Civic: [Unit?][Unit suffix?]-[Civic number][Civic number suffix?]-[Corrected street name], [Municipality name], [Province name], [Country name].
    - Postal: [Unit?][Unit suffix?]-[Civic number][Civic number suffix?]-[Postal street name], [Postal municipality name or old city name used for postal addressing], [Province name], [Country name], [Postal code]. Canada country name must not be included if sending inside Canada.
- Same address components (unit, civic number, street name) can exist in different municipalities but should have different postal codes (and the street name should include a discriminator, see above)
- Different postal codes required for identical addresses in the same municipality, though rare (happens in Laval at least once: same exact address except postal code, but different old city name)

### Database Structure

- PostGIS implementation for spatial data management
- Municipality-based processing approach
- Separation of unit/apartment numbers for multi-unit buildings, though not all units are published, especially for non-residential/commercial/industrial buildings
- Combined streets table that consolidates validated street names across all data sources
- Validation tracking for audit trails and decision history
- Status flags on the combined streets (`is_ignored`, `is_errored`, `is_missing_discriminator`, with their reason) to prevent repeated processing of known invalid entries; a street ignored in every municipality has no municipality code

### Quality Assurance

- Interactive validation workflow ensures human oversight for ambiguous cases
- Similarity algorithms help identify potential matches across data sources
- Source-specific field preservation maintains data lineage
- Comprehensive logging of all validation decisions
- Support for future revalidation of proposed/under-construction streets
