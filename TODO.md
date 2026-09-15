# TODO

## Create migrations for AQ and property registry (needed for foreign keys and testing)

- [x] Create migration for AQ Routes
- [x] Create migrations for AQ Adresses
- [x] Update AQ migrations to use cp and no lot adresses (need to get the original sql)
- [x] Create migrations for role_foncier (property registry)
- [x] Update all geog serializer to use the new one from stat_can_oda (no need for mappers to change from HEX to text for db)
- [x] Add a alt_names array to combined streets table
- [ ] Add integration tests for all tables/import clis (see stat_can_oda integration tests)
- [ ] fix rust tests to be able to remove --tests -- --test-threads=1 from command line (make them parallelizable)
- [ ] use a crate to convert automatically from geo types/geojson to wkt/postgis (postgis?, geo_postgis? wkt?)
- [ ] Some street names in property registry has latin accents, others not (latin characters are correctly dealt with already). Street name is usually in uppercase and the generic with numbers can be reversed (Avenue 3e instead or 3e Avenue). We need to be able to deal with these issues
- [ ] Deal with street names that are different left and right on municipal boundaries (RQA is address-centric; reassess with points rather than left/right route sides)
- [ ] Remove created_at and updated_at from types and queries
- [x] Add more test for street parsing (Rue de la Rue, Rue du Lac de la Rue, Rue Grande Allée, Rue de la Grande Allée, Grande Allée, Grand Boulevard, etc.)
- [ ] Use the alt_names array in combined streets table and deal with osm alt names (separately or they must match, trigger warning/error if they do not?)
- [x] when running with show all streets, we should be able to change an action, so we need to delete all the previous validations and combined streets and recreate them according to the new action. We should also show the previous action. Same for ignore, we should delete the ignore combined if changed.
- [ ] test edit action/validation/combined
- [ ] add tests to the actions and db queries associated with them
- [ ] when a street has the same normalized but distinct discriminators, we should be able to fix and associate addresses and road segments to the correct discriminator. Example: we have "Rue des Lauriers" in a municipality, which has coverage from DGEQ, OSM, PR, but AQ has 3 separate entities: "Rue des Lauriers (Saint-Jean)", "Rue des Lauriers (Saint-Alfred)" and "Rue des Lauriers (Maturin)". It means that the same street name appear at three distinct boroughs or parts of the same municipality. However, some/most sources do not distinguish the discriminator. First, we should check if any address (civic number) is duplicated on distinct segments. If they are, we need to be able to correct/fix them and associate the correct discriminator. But no matter if there are duplicates or not in the addresses (civic number), we should have a way to associate the correct segment with the correct discriminator, and this means a geographic interface or a third party tool like QGIS.
- [ ] addresses: deal with errors in osm data (like civic numbers not starting with integers, municipalities not found in quebec municipalities or postal city names, etc.)
- [ ] addresses: deal with ranges of civic numbers and suffixes in property registry
