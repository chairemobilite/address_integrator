# TODO

## Create migrations for AQ and property registry (needed for foreign keys and testing)
- [x] Create migration for AQ Routes
- [ ] Create migrations for AQ Adresses
- [ ] Update AQ migrations to use cp and no lot adresses (need to get the original sql)
- [x] Create migrations for role_foncier (property registry)
- [ ] Update all geog serializer to use the new one from stat_can_oda (no need for mappers to change from HEX to text for db)
- [ ] Add a alt_names array to combined streets table