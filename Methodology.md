# Address Normalization Methodology for Quebec Province

The validation of the street names across the sources and their correction in OpenStreetMap are
described in [Methodology-StreetNames.md](Methodology-StreetNames.md).

## Data Sources Overview

### Primary Sources

1. **DGEQ (Directeur général des élections)**
   Contains all residential and non-residential addresses no matter if there is an elector residing there or not, with unique unit/apartment numbers, civic number, street name, postal code, municipality code and postal municipality name (could differ from official municipality name). Not yet publicy available.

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

## Street Name Components and Normalization

### Components of a Street Name

Street names in Quebec are parsed into several components to enable proper normalization and comparison:

- **Generic**: The type of street (e.g., "Rue", "Avenue", "Boulevard", "Chemin")
- **Specific**: The distinctive part of the street name (e.g., "Pins" for "Rue des Pins", "Laurier", "Saint-Laurent"). Some would include the determinant but we do not.
- **Determinant**: Articles or prepositions that may precede the specific part (e.g., "de la", "du", "des") In french: "particule de liaison"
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

The system includes an interactive CLI tool for validating and consolidating street names across multiple data sources:

### Validation Actions

Users can choose from the following actions when resolving street name discrepancies:

- **(k) Keep**: Keep the street name as is as a separate entry
- **(r/#) Replace**: Replace with a similar name found in other sources (can select by number)
- **(a) Add Alternate**: Add as an alternate name to an existing street
- **(i) Ignore All**: Ignore this street name for all municipalities
- **(b) Ignore Boundary**: Ignore because street touches boundary but is not in municipality
- **(m) Ignore Municipality**: Ignore only for this specific municipality
- **(v) Validate Later**: Add to investigate/validate later list
- **(e) Edit**: Manually edit/correct the street name
- **(f) Future**: Mark as proposed or under construction (recheck in the future)

### Combined Street Records

The system maintains combined street records that include:

- **Source Information**: Tracks which data sources contain each street name
- **Source-Specific Names**: Preserves original names from each source
- **Parsed Components**: All normalized components for comparison
- **Validation History**: Tracks all validation decisions made
- **Alternative Names**: OSM alternative names and user-defined alternates

## Key Considerations

### Address Uniqueness Rules and Formatting

- Addresses must be unique within each municipality (unit/apartment number, civic number, street name, including orientation, also called direction: North/South/East/West or North-East/... and street type (Rue, Allée, Avenue, etc.)). However, because of municipal fusions, this is not always the case, especially in the case of the city of Montreal, Laval, Longueuil, and Quebec City. In these case, the borough name, or old city name must also be used to distinguish between addresses.
- Civic addresses may have suffixes (usually letters, like 123A, rue des Cascades) where A is the suffix and 123 is the civic number. Unit numbers appear before the civic number (100-123 rue des Cascades) where 100 is the unit number and 123 is the civic number (this is the default Canada Post formatting). Units may have suffixes too, like 100A-123, rue des Cascades.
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
- Ignored streets table to prevent repeated processing of known invalid entries

### Quality Assurance

- Interactive validation workflow ensures human oversight for ambiguous cases
- Similarity algorithms help identify potential matches across data sources
- Source-specific field preservation maintains data lineage
- Comprehensive logging of all validation decisions
- Support for future revalidation of proposed/under-construction streets
