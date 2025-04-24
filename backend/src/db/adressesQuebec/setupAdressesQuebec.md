_Note: This process is for importing AQ (Adresse Québec) data in MapInfo (.tab) format._

## Where to find information

- [officiel website](https://mrnf.gouv.qc.ca/repertoire-geographique/adresses-quebec-reseau-routier/)
- [official guide](backend/src/db/adressesQuebec/guideAdressesQuebec2023.pdf)

### Pre-requisites

1.  Set environment variables for your database name and the target schema. Replace `"your_db_name"` and `"your_schema_name"` with your actual values the schma name should be the year.

    ```bash
    export DB_NAME="your_db_name"
    export SCHEMA_NAME="your_schema_name"
    # Example:
    # export DB_NAME="adresses_quebec"
    # export SCHEMA_NAME="2025"
    ```

2.  `cd` to the main AQ data directory containing the subfolders (`AQreseau`, `AQreseauPlus`, etc.).

---

**Note:** The following `ogr2ogr` commands use the environment variables `$DB_NAME` and `$SCHEMA_NAME`. The SQL commands also use `$SCHEMA_NAME`. If executing SQL commands directly using `psql`, you might need to replace `$SCHEMA_NAME` manually or use `psql`'s variable substitution features (e.g., `\set schema_name ${SCHEMA_NAME}`).

---

### AQ Reseau

Import `AQ_ROUTES.tab` (Linestring):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseau/AQ_ROUTES.tab -t_srs EPSG:4326 -nln aq_reseau_aq_routes -progress
```

Convert geometry to geography:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_aq_routes ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_aq_routes RENAME COLUMN wkb_geometry TO geog;
```

### AQ Reseau +

Import Linestring data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Transport_maritime.tab -t_srs EPSG:4326 -nln aq_reseau_plus_transport_maritime -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Sentiers_quad_FQCQ.tab -t_srs EPSG:4326 -nln aq_reseau_plus_sentiers_quad_fqcq -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Route_Verte.tab -t_srs EPSG:4326 -nln aq_reseau_plus_route_verte -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Route_Blanche.tab -t_srs EPSG:4326 -nln aq_reseau_plus_route_blanche -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Reseau_ferroviaire.tab -t_srs EPSG:4326 -nln aq_reseau_plus_reseau_ferroviaire -progress
```

Import `Reseau_routier.tab` (_took around 5-10 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Reseau_routier.tab -t_srs EPSG:4326 -nln aq_reseau_plus_reseau_routier -progress
```

Import `Sentiers_motoneige_FCMQ.tab` (_Note: MultiLineString in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Sentiers_motoneige_FCMQ.tab -t_srs EPSG:4326 -nln aq_reseau_plus_sentiers_motoneige_fcmq -nlt MULTILINESTRING -nlt PROMOTE_TO_MULTI -progress
```

Import Point data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Ponts.tab -t_srs EPSG:4326 -nln aq_reseau_plus_ponts -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Reseau_ferroviaire_PN.tab -t_srs EPSG:4326 -nln aq_reseau_plus_reseau_ferroviaire_pn -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQreseauPlus/Transport_aerien.tab -t_srs EPSG:4326 -nln aq_reseau_plus_transport_aerien -progress
```

Convert geometries to geography for `AQreseauPlus` tables:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_transport_maritime ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_transport_maritime RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_transport_aerien ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_transport_aerien RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_sentiers_quad_fqcq ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_sentiers_quad_fqcq RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_sentiers_motoneige_fcmq ALTER COLUMN wkb_geometry TYPE Geography(MultiLineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(MultiLineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_sentiers_motoneige_fcmq RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_route_verte ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_route_verte RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_route_blanche ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_route_blanche RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_ferroviaire_pn ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_ferroviaire_pn RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_ferroviaire ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_ferroviaire RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_ponts ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_ponts RENAME COLUMN wkb_geometry TO geog;

/* took 30 sec in 2024 */
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_routier ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_reseau_plus_reseau_routier RENAME COLUMN wkb_geometry TO geog;
```

### AQ Pro

Import Linestring data:

Import `AQ_ROUTES.tab` (_took around 3 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_ROUTES.tab -t_srs EPSG:4326 -nln aq_pro_aq_routes -progress
```

Import `AQ_ROUTES_DETRUITES.tab`:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_ROUTES_DETRUITES.tab -t_srs EPSG:4326 -nln aq_pro_aq_routes_detruites -progress
```

Import tables with no geometry:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_ODONYMES.tab -t_srs EPSG:4326 -nln aq_pro_aq_odonymes -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_MUNICIPALITES.tab -t_srs EPSG:4326 -nln aq_pro_aq_municipalites -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_ARRONDISSEMENTS.tab -t_srs EPSG:4326 -nln aq_pro_aq_arrondissements -progress
```

Import Point data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQpro/AQ_CODES_POSTAUX.tab -t_srs EPSG:4326 -nln aq_pro_aq_codes_postaux -progress
```

Convert geometries and add indexes/constraints for `AQpro` tables:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_routes ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_routes RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON ${SCHEMA_NAME}.aq_pro_aq_routes (idrte);
ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_routes ADD CONSTRAINT aq_routes_unique_idrte UNIQUE (idrte);

ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_routes_detruites ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_routes_detruites RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_codes_postaux ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_pro_aq_codes_postaux RENAME COLUMN wkb_geometry TO geog;
```

### AQ Geo

Import Linestring data:

Import `AQ_ROUTES.tab` (_took around 2 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeo/AQ_ROUTES.tab -t_srs EPSG:4326 -nln aq_geo_aq_routes -progress
```

Import Point data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeo/AQ_CODES_POSTAUX.tab -t_srs EPSG:4326 -nln aq_geo_aq_codes_postaux -progress
```

Convert geometries and add indexes/constraints for `AQgeo` tables (_took 10 sec in 2024_):

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_geo_aq_routes ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_geo_aq_routes RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON ${SCHEMA_NAME}.aq_geo_aq_routes (idrte);
ALTER TABLE ${SCHEMA_NAME}.aq_geo_aq_routes ADD CONSTRAINT aq_geo_aq_routes_unique_idrte UNIQUE (idrte);

ALTER TABLE ${SCHEMA_NAME}.aq_geo_aq_codes_postaux ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_geo_aq_codes_postaux RENAME COLUMN wkb_geometry TO geog;
```

### AQ Geobati

Import Point data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_UNITES_DETRUITES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_unites_detruites -progress
```

Import `AQ_UNITES.tab` (_took around 5 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_UNITES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_unites -progress
```

Import `AQ_ADRESSES_DETRUITES.tab`:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_ADRESSES_DETRUITES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_adresses_detruites -progress
```

Import `AQ_ADRESSES.tab` (_took around 7 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_adresses -progress
```

Import tables with no geometry:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_NOLOT_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_nolot_adresses -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQgeobati/AQ_CP_ADRESSES.tab -t_srs EPSG:4326 -nln aq_geobati_aq_cp_adresses -progress
```

Convert geometries and add indexes/constraints for `AQgeobati` tables:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites_detruites ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites_detruites RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses_detruites ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses_detruites RENAME COLUMN wkb_geometry TO geog;

/* took 40 sec in 2024 */
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON ${SCHEMA_NAME}.aq_geobati_aq_adresses (idrte);
CREATE INDEX ON ${SCHEMA_NAME}.aq_geobati_aq_adresses (idadr);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses ADD CONSTRAINT aq_geobati_aq_adresses_unique_idadr UNIQUE (idadr);
UPDATE ${SCHEMA_NAME}.aq_geobati_aq_adresses SET idrte = NULL WHERE idrte = '';
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_adresses ADD CONSTRAINT aq_geo_aq_routes_fk FOREIGN KEY (idrte) REFERENCES ${SCHEMA_NAME}.aq_geo_aq_routes (idrte);

ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites RENAME COLUMN wkb_geometry TO geog;
CREATE INDEX ON ${SCHEMA_NAME}.aq_geobati_aq_unites (idadr);
CREATE INDEX ON ${SCHEMA_NAME}.aq_geobati_aq_unites (idunite);
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites ADD CONSTRAINT aq_geobati_aq_unites_idunite_unique UNIQUE (idunite);
UPDATE ${SCHEMA_NAME}.aq_geobati_aq_unites SET idadr = NULL WHERE idadr = '';
ALTER TABLE ${SCHEMA_NAME}.aq_geobati_aq_unites ADD CONSTRAINT aq_adresses_unites_fk FOREIGN KEY (idadr) REFERENCES ${SCHEMA_NAME}.aq_geobati_aq_adresses (idadr);
```

### AQ Direction

Import Linestring data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQdirection/AQ_STRUCTURES.tab -t_srs EPSG:4326 -nln aq_direction_aq_structures -progress
```

Import Point data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQdirection/AQ_SORTIES_AUTOROUTES.tab -t_srs EPSG:4326 -nln aq_direction_aq_sorties_autoroutes -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQdirection/AQ_REPERES_KM.tab -t_srs EPSG:4326 -nln aq_direction_aq_reperes_km -progress
```

Import tables with no geometry:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQdirection/AQ_ROUTES_CHEV.tab -t_srs EPSG:4326 -nln aq_direction_aq_routes_chev -progress
```

Import `AQ_PARCOURS.tab` (_took around 2 minutes in 2024_):

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQdirection/AQ_PARCOURS.tab -t_srs EPSG:4326 -nln aq_direction_aq_parcours -progress
```

Convert geometries for `AQdirection` tables:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_structures ALTER COLUMN wkb_geometry TYPE Geography(LineString, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(LineString);
ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_structures RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_sorties_autoroutes ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_sorties_autoroutes RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_reperes_km ALTER COLUMN wkb_geometry TYPE Geography(Point, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(Point);
ALTER TABLE ${SCHEMA_NAME}.aq_direction_aq_reperes_km RENAME COLUMN wkb_geometry TO geog;
```

### AQ Carto

Import MultiPolygon data:

```bash
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQcarto/AQ_LIM_REG_ADMINISTRATIVES.tab -t_srs EPSG:4326 -nln aq_carto_aq_lim_reg_administratives -nlt MULTIPOLYGON -nlt PROMOTE_TO_MULTI -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQcarto/AQ_LIM_MUNICIPALES.tab -t_srs EPSG:4326 -nln aq_carto_aq_lim_municipales -nlt MULTIPOLYGON -nlt PROMOTE_TO_MULTI -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQcarto/AQ_LIM_MRC.tab -t_srs EPSG:4326 -nln aq_carto_aq_lim_mrc -nlt MULTIPOLYGON -nlt PROMOTE_TO_MULTI -progress
PGCLIENTENCODING=LATIN1 ogr2ogr -f "PostgreSQL" PG:"host=localhost user=postgres dbname=${DB_NAME} port=5435 schemas=${SCHEMA_NAME}" AQcarto/AQ_LIM_ARRONDISSEMENTS.tab -t_srs EPSG:4326 -nln aq_carto_aq_lim_arrondissements -nlt MULTIPOLYGON -nlt PROMOTE_TO_MULTI -progress
```

Convert geometries for `AQcarto` tables:

```sql
ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_reg_administratives ALTER COLUMN wkb_geometry TYPE Geography(MultiPolygon, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(MultiPolygon);
ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_reg_administratives RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_municipales ALTER COLUMN wkb_geometry TYPE Geography(MultiPolygon, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(MultiPolygon);
ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_municipales RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_mrc ALTER COLUMN wkb_geometry TYPE Geography(MultiPolygon, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(MultiPolygon);
ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_mrc RENAME COLUMN wkb_geometry TO geog;

ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_arrondissements ALTER COLUMN wkb_geometry TYPE Geography(MultiPolygon, 4326) USING ST_Transform(ST_SetSRID(wkb_geometry, 4326), 4326 )::Geography(MultiPolygon);
ALTER TABLE ${SCHEMA_NAME}.aq_carto_aq_lim_arrondissements RENAME COLUMN wkb_geometry TO geog;
```

### Create View

Create a view joining addresses with street names:

```sql
CREATE VIEW ${SCHEMA_NAME}.aq_adresses_with_street_names AS
SELECT
    a.idadr,
    a.idrte,
    a.nocivq,
    a.nocivqsuf,
    r.gaodoreclg AS street_name_left,
    r.drodoreclg AS street_name_right,
    a.nolot,
    a.codemun,
    a.codearr,
    a.nbunite,
    a.qualif,
    a.etat,
    a.geog
FROM ${SCHEMA_NAME}.aq_geobati_aq_adresses a
LEFT JOIN ${SCHEMA_NAME}.aq_geo_aq_routes r ON a.idrte = r.idrte;
```
