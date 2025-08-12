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

-- Add integer municipality code columns to aq_geo_aq_routes (filled out later below from aq_pro_aq_routes)
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ADD COLUMN code_int_left INTEGER;
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ADD COLUMN code_int_right INTEGER;

-- Add street name columns to aq_geo_aq_routes (filled out later below from street name components)
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ADD COLUMN street_name_left VARCHAR(255);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes ADD COLUMN street_name_right VARCHAR(255);

ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_codes_postaux ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_codes_postaux RENAME COLUMN wkb_geometry TO geog;
```

### AQ PRO (Routes with Municipality Codes)

Import `AQ_PRO_ROUTES.tab` (LineString with municipality codes):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=DB_HOST user=DB_USER dbname=DB_NAME port=DB_PORT schemas=DB_ADRESSES_QUEBEC_SCHEMA" AQpro/AQ_PRO_ROUTES.tab -t_srs EPSG:4326 -nln aq_pro_aq_routes -progress
```

Convert geometry to geography:

```sql
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes (idrte);
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes (gacodemun);
CREATE INDEX ON DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes (drcodemun);
ALTER TABLE DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes ADD CONSTRAINT aq_pro_aq_routes_unique_idrte UNIQUE (idrte);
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

### Update Municipality Code Integers

After importing all data, populate the integer municipality code columns by joining with the PRO routes table:

```sql
UPDATE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes AS geo
SET
    code_int_left = CASE
        WHEN pro.gacodemun IS NOT NULL AND pro.gacodemun != '' AND pro.gacodemun ~ '^[0-9]+$'
        THEN CAST(pro.gacodemun AS INTEGER)
        ELSE NULL
    END,
    code_int_right = CASE
        WHEN pro.drcodemun IS NOT NULL AND pro.drcodemun != '' AND pro.drcodemun ~ '^[0-9]+$'
        THEN CAST(pro.drcodemun AS INTEGER)
        ELSE NULL
    END
FROM DB_ADRESSES_QUEBEC_SCHEMA.aq_pro_aq_routes AS pro
WHERE geo.idrte = pro.idrte;

-- Add indexes on municipality code integer columns for better query performance
CREATE INDEX aq_geo_aq_routes_code_int_left_idx ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (code_int_left);
CREATE INDEX aq_geo_aq_routes_code_int_right_idx ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (code_int_right);

-- Populate street name columns from street name components
UPDATE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes
SET street_name_left = TRIM(
    REPLACE(
        REPLACE(
            TRIM(
                CASE WHEN gaodogener != '' AND gaodogener IS NOT NULL THEN gaodogener ELSE '' END
                || CASE WHEN gaodoparti != '' AND gaodoparti IS NOT NULL THEN (' ' || gaodoparti) ELSE ''   END
                || CASE WHEN gaodospeci != '' AND gaodospeci IS NOT NULL THEN (' ' || gaodospeci) ELSE ''   END
                || CASE WHEN gaodoorien != '' AND gaodoorien IS NOT NULL THEN (' ' || gaodoorien) ELSE ''   END
            )
            || CASE WHEN gaododiscr != '' AND gaododiscr IS NOT NULL THEN (' (' || gaododiscr || ')') ELSE  '' END,
            '’', ''''
        ),
        ''' ', ''''
    )
);

UPDATE DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes
SET street_name_right = TRIM(
    REPLACE(
        REPLACE(
            TRIM(
                CASE WHEN drodogener != '' AND drodogener IS NOT NULL THEN drodogener ELSE '' END
                || CASE WHEN drodoparti != '' AND drodoparti IS NOT NULL THEN (' ' || drodoparti) ELSE ''   END
                || CASE WHEN drodospeci != '' AND drodospeci IS NOT NULL THEN (' ' || drodospeci) ELSE ''   END
                || CASE WHEN drodoorien != '' AND drodoorien IS NOT NULL THEN (' ' || drodoorien) ELSE ''   END
            )
            || CASE WHEN drododiscr != '' AND drododiscr IS NOT NULL THEN (' (' || drododiscr || ')') ELSE  '' END,
            '’', ''''
        ),
        ''' ', ''''
    )
);

-- Add indexes on street name columns for better query performance
CREATE INDEX aq_geo_aq_routes_street_name_left_idx ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (street_name_left);
CREATE INDEX aq_geo_aq_routes_street_name_right_idx ON DB_ADRESSES_QUEBEC_SCHEMA.aq_geo_aq_routes (street_name_right);
```
