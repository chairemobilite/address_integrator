_Note: This process is for importing Property Assessment Roll (Rôle foncier du Québec) data from GDB format. See https://www.donneesquebec.ca/recherche/dataset/roles-d-evaluation-fonciere-du-quebec_

### Pre-requisites

1. Set environment variables for your database name, year, and previous year for comparison. Replace with your actual values:

    ```bash
    export DB_NAME="your_db_name"
    export DB_PORT="port"
    export YEAR="your_year"
    export PREVIOUS_YEAR="previous_year"
    # Example:
    # export DB_NAME="roles_fonciers_quebec"
    # export DB_PORT="5432"
    # export YEAR="2024"
    # export PREVIOUS_YEAR="2023"
    ```

2. Ensure you have the GDB version 10.0/10_0 from Données Québec for the appropriate year.

---

**Note:** The following commands use the environment variables `$DB_NAME`, `$YEAR`, and `$PREVIOUS_YEAR`. If executing SQL commands directly using `psql`, you might need to replace these variables manually or use `psql`'s variable substitution features.

---

### Initial Import

Import GDB to PostgreSQL with schema:

```bash
ogr2ogr -f "PostgreSQL" -lco SCHEMA=${YEAR} PG:"host=localhost port= ${DB_PORT} user=postgres password=your_password dbname=${DB_NAME}" Role_${YEAR}.gdb
```

Update geometry SRID (performance: query took around 2 min for a typical year):

```sql
SELECT UpdateGeometrySRID('${YEAR}', 'rol_unite_p', 'shape', 4326);
```

### Copy Codes and Lookups

Copy code tables from the previous year (verify if there's any new data first):

```sql
DROP TABLE IF EXISTS "${YEAR}".dom_rejet; CREATE TABLE "${YEAR}".dom_rejet (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_cl_imm_n_resd; CREATE TABLE "${YEAR}".code_cl_imm_n_resd (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_cl_industrielle; CREATE TABLE "${YEAR}".code_cl_industrielle (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_generique_adresse; CREATE TABLE "${YEAR}".code_generique_adresse (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_inscription; CREATE TABLE "${YEAR}".code_inscription (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_lien_adresse; CREATE TABLE "${YEAR}".code_lien_adresse (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_lien_physique; CREATE TABLE "${YEAR}".code_lien_physique (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_orientation_adresse; CREATE TABLE "${YEAR}".code_orientation_adresse (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_partie_immeuble; CREATE TABLE "${YEAR}".code_partie_immeuble (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_statut; CREATE TABLE "${YEAR}".code_statut (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_terrain_vague; CREATE TABLE "${YEAR}".code_terrain_vague (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_zonage_agricole; CREATE TABLE "${YEAR}".code_zonage_agricole (code varchar PRIMARY KEY, descriptio varchar);
DROP TABLE IF EXISTS "${YEAR}".code_utilisation; CREATE TABLE "${YEAR}".code_utilisation (code varchar PRIMARY KEY, descriptio varchar);
```

Insert reference data (choose one of the following methods):

Method 1: Copy from previous year's tables:

```sql
INSERT INTO "${YEAR}".code_utilisation SELECT * FROM "${PREVIOUS_YEAR}".code_utilisation;
INSERT INTO "${YEAR}".code_cl_imm_n_resd SELECT * FROM "${PREVIOUS_YEAR}".code_cl_imm_n_resd;
INSERT INTO "${YEAR}".code_cl_industrielle SELECT * FROM "${PREVIOUS_YEAR}".code_cl_industrielle;
INSERT INTO "${YEAR}".code_generique_adresse SELECT * FROM "${PREVIOUS_YEAR}".code_generique_adresse;
INSERT INTO "${YEAR}".code_inscription SELECT * FROM "${PREVIOUS_YEAR}".code_inscription;
INSERT INTO "${YEAR}".code_lien_adresse SELECT * FROM "${PREVIOUS_YEAR}".code_lien_adresse;
INSERT INTO "${YEAR}".code_lien_physique SELECT * FROM "${PREVIOUS_YEAR}".code_lien_physique;
INSERT INTO "${YEAR}".code_orientation_adresse SELECT * FROM "${PREVIOUS_YEAR}".code_orientation_adresse;
INSERT INTO "${YEAR}".code_partie_immeuble SELECT * FROM "${PREVIOUS_YEAR}".code_partie_immeuble;
INSERT INTO "${YEAR}".code_statut SELECT * FROM "${PREVIOUS_YEAR}".code_statut;
INSERT INTO "${YEAR}".code_terrain_vague SELECT * FROM "${PREVIOUS_YEAR}".code_terrain_vague;
INSERT INTO "${YEAR}".code_zonage_agricole SELECT * FROM "${PREVIOUS_YEAR}".code_zonage_agricole;
INSERT INTO "${YEAR}".dom_rejet SELECT * FROM "${PREVIOUS_YEAR}".dom_rejet;
```

Method 2: Load from CSV files in the lookup tables directory:

```bash
# Navigate to the lookup tables directory
cd backend/src/db/propertyRegistry/lookupTables/

# Import code_utilisation.csv
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_utilisation (code, descriptio) FROM 'code_utilisation.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_cl_imm_n_resd (code, descriptio) FROM 'code_cl_imm_n_resd.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_cl_industrielle (code, descriptio) FROM 'code_cl_industrielle.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_generique_adresse (code, descriptio) FROM 'code_generique_adresse.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_inscription (code, descriptio) FROM 'code_inscription.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_lien_adresse (code, descriptio) FROM 'code_lien_adresse.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_lien_physique (code, descriptio) FROM 'code_lien_physique.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_orientation_adresse (code, descriptio) FROM 'code_orientation_adresse.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_partie_immeuble (code, descriptio) FROM 'code_partie_immeuble.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_statut (code, descriptio) FROM 'code_statut.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_terrain_vague (code, descriptio) FROM 'code_terrain_vague.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".code_zonage_agricole (code, descriptio) FROM 'code_zonage_agricole.csv' DELIMITER ',' CSV HEADER;"
psql -h localhost -p ${DB_PORT} -U postgres -d ${DB_NAME} -c "\COPY \"${YEAR}\".dom_rejet (code, descriptio) FROM 'dom_rejet.csv' DELIMITER ',' CSV HEADER;"
```

Note: Ensure the CSV files exist in the specified directory and follow the expected format with `code` and `descriptio` columns. This method is useful when setting up a new database without a previous year's data or when you need to update the reference data with the latest values.

Update code utilization type:

```sql
ALTER TABLE "${YEAR}".code_utilisation ALTER COLUMN code TYPE smallint USING code::smallint;
```

### Create Schema Structure

Create main tables for property registry data:

```sql
CREATE TABLE "${YEAR}".role_foncier_original (
    id_provinc character varying(23) PRIMARY KEY, /* rol_unite_p.ID_PROVINC */
    geog geography(POINT, 4326) /* rol_unite_p.shape */
);

CREATE TABLE "${YEAR}".role_foncier (
    id_provinc character varying(23) PRIMARY KEY, /* rol_unite_p.ID_PROVINC */
    geog geography(POINT, 4326), /* rol_unite_p.shape */
    is_new boolean, /* is the entry new for this year */
    date_entree smallint, /* rol_unite_p.DATE_ENTREE */
    anrole smallint, /* b05ex1_b05v_unite_evaln.ANROLE */
    code_utilisation smallint, /* See lookup, b05ex1_b05v_unite_evaln.RL0105A */
    code_mun character varying(5), /* rol_unite_p.CODE_MUN */
    land_width_m numeric(8,2), /* b05ex1_b05v_unite_evaln.RL0301A */
    land_area_sq_m numeric(15,2), /* b05ex1_b05v_unite_evaln.RL0302A */
    building_levels smallint, /* b05ex1_b05v_unite_evaln.RL0306A */
    building_start_date smallint, /* b05ex1_b05v_unite_evaln.RL0307A */
    building_start_date_is_estimated boolean, /* E ou R, b05ex1_b05v_unite_evaln.RL0307B */
    building_levels_area_sq_m numeric(8,1), /* b05ex1_b05v_unite_evaln.RL0308A */
    code_lien_physique smallint, /* See lookup, b05ex1_b05v_unite_evaln.RL0309A */
    building_flats smallint, /* b05ex1_b05v_unite_evaln.RL0311A */
    building_rental_rooms smallint, /* b05ex1_b05v_unite_evaln.RL0312A */
    building_non_flats_spaces smallint, /* b05ex1_b05v_unite_evaln.RL0313A */
    value_land bigint, /* b05ex1_b05v_unite_evaln.RL0402A */
    value_building bigint, /* b05ex1_b05v_unite_evaln.RL0403A */
    value_total bigint, /* b05ex1_b05v_unite_evaln.RL0404A */
    geog_changed_entrance_aligned boolean,
    geog_changed_entrance_aligned_distance_m bigint,
    value_changed boolean,
    postal_code character varying(12),
    non_contiguous_addresses boolean,
    addresses character varying[],
    addresses_text character varying,
    code_utilisation_description character varying,
    count_addresses integer,
    mat18_building_id bigint,
    mat18_local_id integer,
    count_locals_in_building integer,
    count_flats_in_building integer,
    geog_approximate boolean,
    geog_approximate_max_error_distance_m integer,
    geog_approximate_note character varying,
    addresses_count integer,
    is_in_od_montreal boolean,
    is_ignored boolean
);

CREATE TABLE "${YEAR}".role_foncier_adresses (
    id SERIAL PRIMARY KEY,
    id_provinc character varying(23) NOT NULL, /* rol_unite_p.ID_PROVINC */
    code_mun character varying(5), /* rol_unite_p.CODE_MUN */
    postal_code character varying(12),
    address_civic_number_start integer, /* b05ex1_b05v_adr_unite_evaln.RL0101A */
    address_civic_letter_start character varying(4), /* b05ex1_b05v_adr_unite_evaln.RL0101B */
    address_civic_number_end integer, /* b05ex1_b05v_adr_unite_evaln.RL0101C */
    address_civic_letter_end character varying(4), /* b05ex1_b05v_adr_unite_evaln.RL0101D */
    code_generique_adresse character varying(2), /* See lookup, b05ex1_b05v_adr_unite_evaln.RL0101E */
    code_lien_adresse character varying(1), /* See lookup, b05ex1_b05v_adr_unite_evaln.RL0101F */
    address_street_name character varying(255), /* b05ex1_b05v_adr_unite_evaln.RL0101G */
    code_orientation_adresse character varying(2), /* See lookup, b05ex1_b05v_adr_unite_evaln.RL0101H */
    address_app_number character varying(5), /* b05ex1_b05v_adr_unite_evaln.RL0101I */
    address_complement character varying(5), /* b05ex1_b05v_adr_unite_evaln.RL0101J */
    value_changed boolean /* true means any other value than geog is different from previous landrole year */
);
```

### Create Indexes

Create necessary indexes for performance optimization:

```sql
CREATE INDEX rol_unite_p_id_provinc ON "${YEAR}".rol_unite_p (id_provinc);
CREATE INDEX r_id_provinc ON "${YEAR}".role_foncier (id_provinc);
CREATE INDEX e_id_provinc ON "${YEAR}".b05ex1_b05v_unite_evaln (id_provinc);
CREATE INDEX a_id_provinc ON "${YEAR}".b05ex1_b05v_adr_unite_evaln (id_provinc);
CREATE INDEX rfa_id_provinc ON "${YEAR}".role_foncier_adresses (id_provinc);
```

### Import Address Data

Insert address information into the addresses table:

```sql
INSERT INTO "${YEAR}".role_foncier_adresses (
    id_provinc,
    code_mun,
    address_civic_number_start,
    address_civic_letter_start,
    address_civic_number_end,
    address_civic_letter_end,
    code_generique_adresse,
    code_lien_adresse,
    address_street_name,
    code_orientation_adresse,
    address_app_number,
    address_complement
)
SELECT
    r.id_provinc,
    r.code_mun,
    CAST(a.RL0101A as integer),
    a.RL0101B,
    CAST(a.RL0101C as integer),
    a.RL0101D,
    a.RL0101E,
    a.RL0101F,
    a.RL0101G,
    a.RL0101H,
    a.RL0101I,
    a.RL0101J
FROM "${YEAR}".rol_unite_p r
LEFT JOIN "${YEAR}".b05ex1_b05v_adr_unite_evaln a ON r.id_provinc = a.id_provinc
ORDER BY r.objectid;
```

### Import Property Data

Insert property data into the main table:

```sql
INSERT INTO "${YEAR}".role_foncier (
    id_provinc,
    geog,
    date_entree,
    anrole,
    code_utilisation,
    code_mun,
    land_width_m,
    land_area_sq_m,
    building_levels,
    building_start_date,
    building_start_date_is_estimated,
    building_levels_area_sq_m,
    code_lien_physique,
    building_flats,
    building_rental_rooms,
    building_non_flats_spaces,
    value_land,
    value_building,
    value_total,
    mat18_building_id,
    mat18_local_id
)
SELECT
    r.id_provinc,
    r.shape,
    CAST(r.date_entree AS integer),
    CAST(e.anrole AS integer),
    CAST(e.RL0105A AS integer),
    r.code_mun,
    e.RL0301A,
    e.RL0302A,
    e.RL0306A,
    CAST(e.RL0307A as integer),
    CASE WHEN e.RL0307B = 'E' THEN true ELSE false END,
    e.RL0308A,
    CAST(e.RL0309A as integer),
    e.RL0311A,
    e.RL0312A,
    e.RL0313A,
    e.RL0402A,
    e.RL0403A,
    e.RL0404A,
    CASE WHEN substring(r.id_provinc from 6 for 14)::bigint = 0 THEN NULL ELSE substring(r.id_provinc from 6 for 14)::bigint END,
    CASE WHEN substring(r.id_provinc from 20 for 4)::integer = 0 THEN NULL ELSE substring(r.id_provinc from 20 for 4)::integer END
FROM "${YEAR}".rol_unite_p r
LEFT JOIN "${YEAR}".b05ex1_b05v_unite_evaln e ON r.id_provinc = e.id_provinc
ORDER BY r.objectid;
```

### Store Original Geometry

Save the original geometry for comparison and validation:

```sql
INSERT INTO "${YEAR}".role_foncier_original (
    id_provinc,
    geog
)
SELECT
    r.id_provinc,
    r.shape
FROM "${YEAR}".rol_unite_p r
ORDER BY r.objectid;
```

### Create Additional Indexes

```sql
CREATE INDEX r_geog_original ON "${YEAR}".role_foncier USING GIST (geog);
CREATE INDEX r_geog ON "${YEAR}".role_foncier USING GIST (geog);
CREATE INDEX r_geog_changed_entrance_aligned ON "${YEAR}".role_foncier (geog_changed_entrance_aligned);
CREATE INDEX r_mat18_building_id ON "${YEAR}".role_foncier (mat18_building_id);
```

### Add Foreign Key Constraints

```sql
ALTER TABLE "${YEAR}".role_foncier
ADD CONSTRAINT role_foncier_code_utilisation
FOREIGN KEY (code_utilisation)
REFERENCES "${YEAR}".code_utilisation (code);

CREATE INDEX role_foncier_code ON "${YEAR}".role_foncier (code_utilisation);
```

### Identify New Properties

Identify properties that are new in this year's data:

```sql
UPDATE "${YEAR}".role_foncier SET is_new = TRUE WHERE id_provinc IN
(SELECT r_new.id_provinc FROM "${YEAR}".role_foncier AS r_new
LEFT JOIN "${PREVIOUS_YEAR}".role_foncier r_old ON r_old.id_provinc = r_new.id_provinc
GROUP BY r_new.id_provinc
HAVING COUNT(r_old.id_provinc) = 0);
```

### Calculate Counts and Aggregates

Calculate count of local units in buildings:

```sql
WITH c1 AS (
SELECT
r.mat18_building_id, COUNT(*) as count_locals
FROM "${YEAR}".role_foncier r
WHERE r.mat18_local_id IS NOT NULL
GROUP BY code_mun, r.mat18_building_id
ORDER BY r.mat18_building_id)
UPDATE "${YEAR}".role_foncier r SET count_locals_in_building = c1.count_locals
FROM c1
WHERE r.mat18_local_id IS NOT NULL AND r.mat18_building_id = c1.mat18_building_id;
```

Calculate count of flats in buildings:

```sql
WITH c1 AS (
SELECT
r.mat18_building_id, SUM(COALESCE(building_flats, 0) + COALESCE(building_rental_rooms, 0)) as count_flats
FROM "${YEAR}".role_foncier r
WHERE r.mat18_local_id IS NOT NULL
GROUP BY code_mun, r.mat18_building_id
ORDER BY r.mat18_building_id)
UPDATE "${YEAR}".role_foncier r SET count_flats_in_building = c1.count_flats
FROM c1
WHERE r.mat18_local_id IS NOT NULL AND r.mat18_building_id = c1.mat18_building_id;
```

Calculate number of addresses per property:

```sql
WITH result_count AS (
	SELECT r.id_provinc, COUNT(DISTINCT r_a.id) AS count_addresses
  	FROM "${YEAR}".role_foncier r LEFT JOIN "${YEAR}".role_foncier_adresses r_a
    ON r.id_provinc = r_a.id_provinc
	GROUP BY r.id_provinc
)
UPDATE "${YEAR}".role_foncier r SET addresses_count = result_count.count_addresses
FROM result_count
WHERE result_count.id_provinc = r.id_provinc;
```

### Update Geometry Changes

Apply geometry changes from previous year for continuity:

```sql
WITH geog_match AS (
SELECT
    r_old_orig.id_provinc,
    r_old_orig.geog AS old_geog,
    r_old.geog AS updated_geog,
    r_old.geog_changed_entrance_aligned_distance_m AS distance,
    r_old.geog_approximate AS geog_approximate,
    r_old.is_ignored AS is_ignored,
    r_old.is_in_od_montreal AS is_in_od_montreal
FROM "${PREVIOUS_YEAR}".role_foncier_original r_old_orig
LEFT JOIN "${PREVIOUS_YEAR}".role_foncier r_old ON r_old.id_provinc = r_old_orig.id_provinc
WHERE r_old.geog_changed_entrance_aligned IS TRUE
)
UPDATE "${YEAR}".role_foncier r_new SET geog = geog_match.updated_geog, geog_changed_entrance_aligned = true, geog_changed_entrance_aligned_distance_m = geog_match.distance, geog_approximate = geog_match.geog_approximate
FROM geog_match
WHERE geog_match.id_provinc = r_new.id_provinc AND geog_match.old_geog = r_new.geog;
```

### Join with Postal Codes

Match postal codes with property registry points:

```sql
WITH postal_codes_match AS (
SELECT r.id_provinc, g_postalcode FROM "${YEAR}".role_foncier r
LEFT JOIN "${PREVIOUS_YEAR}".dmti_localdeliveryunits_${PREVIOUS_YEAR}_s_poly pc ON ST_INTERSECTS(pc.geog, r.geog)
GROUP BY r.id_provinc, g_postalcode
)
UPDATE "${YEAR}".role_foncier r SET postal_code = pcm.g_postalcode
FROM postal_codes_match pcm
WHERE pcm.id_provinc = r.id_provinc;
```

### Add Foreign Key Constraints for Addresses

```sql
ALTER TABLE "${YEAR}".role_foncier_adresses
    ADD CONSTRAINT fk_code_lien_adresse FOREIGN KEY (code_lien_adresse) REFERENCES "${YEAR}".code_lien_adresse (CODE);
ALTER TABLE "${YEAR}".role_foncier_adresses
    ADD CONSTRAINT fk_code_orientation_adresse FOREIGN KEY (code_orientation_adresse) REFERENCES "${YEAR}".code_orientation_adresse (CODE);
ALTER TABLE "${YEAR}".role_foncier_adresses
    ADD CONSTRAINT fk_code_generique_adresse FOREIGN KEY (code_generique_adresse) REFERENCES "${YEAR}".code_generique_adresse (CODE);
```

### Create Formatted Addresses View

```sql
DROP VIEW IF EXISTS "${YEAR}".addresses_formatted;
CREATE VIEW "${YEAR}".addresses_formatted AS SELECT
id,
rfa.id_provinc,
(ST_Y(rf.geog::geometry))::text || ',' || (ST_X(rf.geog::geometry))::text as lat_lon,
trim(regexp_replace(concat_ws('', (CASE WHEN address_app_number IS NOT NULL THEN address_app_number END),
(' ' || CASE WHEN address_civic_number_start IS NOT NULL THEN address_civic_number_start END),
(CASE WHEN address_civic_letter_start IS NOT NULL THEN '-' || address_civic_letter_start END),
(' ' || CASE WHEN address_civic_number_end IS NOT NULL THEN ' - ' || address_civic_number_end END),
(CASE WHEN address_civic_letter_end IS NOT NULL THEN '-' || address_civic_letter_end END),
(' ' || CASE WHEN cg.descriptio IS NOT NULL THEN cg.descriptio END),
(' ' || CASE WHEN cl.descriptio IS NOT NULL THEN cl.descriptio END),
(' ' || CASE WHEN address_street_name IS NOT NULL THEN address_street_name END),
(' ' || CASE WHEN rf.postal_code IS NOT NULL THEN rf.postal_code END),
(' ' || CASE WHEN co.descriptio IS NOT NULL THEN co.descriptio END)), '\s+', ' ', 'g'))
as address_text,
rf.postal_code as postal_code,
rfa.code_mun as code_mun,
address_app_number,
address_civic_number_start,
address_civic_letter_start,
address_civic_number_end,
address_civic_letter_end,
cg.descriptio as generique,
cl.descriptio as lien,
address_street_name,
co.descriptio as orientation,
address_complement,
rfa.value_changed
FROM "${YEAR}".role_foncier_adresses rfa
LEFT JOIN
"${YEAR}".role_foncier rf ON rf.id_provinc = rfa.id_provinc
LEFT JOIN
"${YEAR}".code_generique_adresse cg ON cg.CODE = rfa.code_generique_adresse
LEFT JOIN
"${YEAR}".code_lien_adresse cl ON cl.CODE = rfa.code_lien_adresse
LEFT JOIN
"${YEAR}".code_orientation_adresse co ON co.CODE = rfa.code_orientation_adresse
ORDER BY id_provinc;
```

### Create Aggregated Addresses View

```sql
DROP VIEW IF EXISTS "${YEAR}".addresses_aggregate;
CREATE MATERIALIZED VIEW "${YEAR}".addresses_aggregate AS SELECT
rf.id_provinc,
array_agg(address_text) AS addresses,
array_to_string(array_agg(address_text), '|') AS addresses_text
FROM "${YEAR}".role_foncier rf
LEFT JOIN "${YEAR}".addresses_formatted af ON af.id_provinc = rf.id_provinc
GROUP BY rf.id_provinc ORDER BY rf.id_provinc;

UPDATE "${YEAR}".role_foncier rf SET addresses = aa.addresses, addresses_text = aa.addresses_text
FROM "${YEAR}".addresses_aggregate aa
WHERE rf.id_provinc = aa.id_provinc;
```

### Update Usage Descriptions

Add code utilization descriptions to the main table for easier reference:

```sql
UPDATE "${YEAR}".role_foncier rf SET code_utilisation_description = c.descriptio
FROM "${YEAR}".code_utilisation c
WHERE c.code = rf.code_utilisation;
```

### Update Montreal Territory Flag

Flag properties that are in Montreal's Origin-Destination survey territory:

```sql
CREATE INDEX role_foncier_code_mun_idx ON "${YEAR}".role_foncier (code_mun);
UPDATE "${YEAR}".role_foncier r SET is_in_od_montreal = CASE WHEN code_mun IN (
    '52007',
    '52017',
    /* ... many more municipality codes ... */
    '77065'
) THEN TRUE ELSE FALSE END;
CREATE INDEX role_foncier_is_in_od_montreal_idx ON "${YEAR}".role_foncier (is_in_od_montreal);
CREATE INDEX role_foncier_is_ignored_idx ON "${YEAR}".role_foncier (is_ignored);
```

### Create Change Tracking Trigger

Create trigger to track geometry changes:

```sql
CREATE OR REPLACE FUNCTION "${YEAR}".set_geog_changed_entrance_aligned_to_true()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.geog_changed_entrance_aligned = true;
    RETURN NEW;
END;
$$;

CREATE TRIGGER
tr_role_foncier_update_geog
BEFORE INSERT OR UPDATE of geog on
"${YEAR}".role_foncier
FOR EACH ROW EXECUTE PROCEDURE "${YEAR}".set_geog_changed_entrance_aligned_to_true();
```

### Create Views for QGIS Access

Create views for better performance in QGIS:

```sql
CREATE VIEW "${YEAR}".by_municipality_code AS
SELECT *
   FROM "${YEAR}".role_foncier
  WHERE
  role_foncier.is_ignored IS NOT TRUE AND
  role_foncier.code_mun::text = '49058'::text AND
  (role_foncier.code_utilisation <> ALL (ARRAY[4215, 4111]));

CREATE VIEW "${YEAR}".large_area_flats AS
 SELECT *
   FROM "${YEAR}".role_foncier
  WHERE
  role_foncier.is_ignored IS NOT TRUE AND
  (role_foncier.land_area_sq_m IS NULL OR role_foncier.land_area_sq_m >= 10000::numeric) AND
  role_foncier.is_in_od_montreal IS TRUE AND
  (role_foncier.code_utilisation <> ALL (ARRAY[4215, 4111]))
  AND
  (
    ((value_building IS NOT NULL AND value_building <> 0) OR building_flats >= 1
    ) OR (role_foncier.code_utilisation >= 1000 AND role_foncier.code_utilisation < 4500) OR (role_foncier.code_utilisation >= 4700 AND role_foncier.code_utilisation <= 7999)
);

CREATE VIEW "${YEAR}".all_no_filter AS
 SELECT *
   FROM "${YEAR}".role_foncier
  WHERE
  role_foncier.is_ignored IS NOT TRUE AND
  role_foncier.is_in_od_montreal IS TRUE AND
  role_foncier.code_utilisation <> ALL (ARRAY[4215, 4111]);
```
