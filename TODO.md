# TODO

## Create migrations for AQ and property registry (needed for foreign keys and testing)

- [x] Create migration for AQ Routes
- [x] Create migrations for AQ Adresses
- [x] Update AQ migrations to use cp and no lot adresses (need to get the original sql)
- [x] Create migrations for role_foncier (property registry)
- [x] Update all geog serializer to use the new one from stat_can_oda (no need for mappers to change from HEX to text for db)
- [ ] Add a alt_names array to combined streets table
- [ ] Add integration tests for all tables/import clis (see stat_can_oda integration tests)
- [ ] fix rust tests to be able to remove --tests -- --test-threads=1 from command line (make them parallelizable)
- [ ] use a crate to convert automatically from geo types/geojson to wkt/postgis (postgis?, geo_postgis? wkt?)
