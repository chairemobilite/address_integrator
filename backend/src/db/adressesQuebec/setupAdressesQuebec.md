_Note: This process is for importing AQ (Adresse Québec) data in MapInfo (.tab) format._

## Where to find information

- [officiel website](https://mrnf.gouv.qc.ca/repertoire-geographique/adresses-quebec-reseau-routier/)
- [official guide](backend/src/db/adressesQuebec/AqGuideUtilisateurs2025.pdf)

### AQ Reseau

Import `AQ_ROUTES.tab` (Linestring) and `AQ_CODES_POSTAUX.tab` (Point) (Replace DB_HOST, DB_NAME, DB_USER, DB_PORT and DB_ADRESSES_QUEBEC_SCHEMA by correct values from .env):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeo/AQ_ROUTES.tab -t_srs EPSG:4326 -nln aq_geo_aq_routes -progress
```

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeo/AQ_CODES_POSTAUX.tab -t_srs EPSG:4326 -nln aq_geo_aq_codes_postaux -progress
```

Convert geometry to geography:

```sql
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (idrte);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ADD CONSTRAINT aq_geo_aq_routes_unique_idrte UNIQUE (idrte);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_codes_postaux ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_codes_postaux RENAME COLUMN wkb_geometry TO geog;
```

### AQ Geobati

Import addresses and units (Point):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeobati/AQ_UNITES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_unites -progress
```

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeobati/AQ_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_adresses -progress
```

Import join tables (No geometry):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeobati/AQ_NOLOT_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_nolot_adresses -progress
```

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQgeobati/AQ_CP_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_cp_adresses -progress
```


Convert geometries and add indexes/constraints for `AQgeobati` tables:

```sql
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses (idrte);
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses (idadr);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses ADD CONSTRAINT aq_geobati_aq_adresses_unique_idadr UNIQUE (idadr);
UPDATE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses SET idrte = NULL WHERE idrte = '';
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses ADD CONSTRAINT aq_geo_aq_routes_fk FOREIGN KEY (idrte) REFERENCES DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (idrte);

ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites (idadr);
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites (idunite);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites ADD CONSTRAINT aq_geobati_aq_unites_idunite_unique UNIQUE (idunite);
UPDATE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites SET idadr = NULL WHERE idadr = '';
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_unites ADD CONSTRAINT aq_adresses_unites_fk FOREIGN KEY (idadr) REFERENCES DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses (idadr);
```

### Create View

Create a view joining addresses with street names:

```sql
CREATE VIEW DB_ADRESSES_QUEBEC_SCHEMA.aq_adresses_routes AS
SELECT
    a.*,
    r.gaodoreclg,
    r.drodoreclg
FROM DB_ADRESSES_QUEBEC_SCHEMA.aq_geobati_aq_adresses a
LEFT JOIN DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes r ON a.idrte = r.idrte;
```
