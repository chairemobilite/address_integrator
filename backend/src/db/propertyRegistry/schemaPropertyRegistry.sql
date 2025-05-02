/* 
This table should not be migrated or setup here, it should already exist outside this
This schema does not fit the original official schema. 
It has been modified by Chaire Mobilite and must be imported using a special command line file
*/

CREATE TABLE "2024".role_foncier (
    id_provinc character varying(23) NOT NULL,
    geog public.geography(Point,4326),
    is_new boolean,
    date_entree smallint,
    anrole smallint,
    code_utilisation smallint,
    code_mun character varying(5),
    land_width_m numeric(8,2),
    land_area_sq_m numeric(15,2),
    building_levels smallint,
    building_start_date smallint,
    building_start_date_is_estimated boolean,
    building_levels_area_sq_m numeric(8,1),
    code_lien_physique smallint,
    building_flats smallint,
    building_rental_rooms smallint,
    building_non_flats_spaces smallint,
    value_land bigint,
    value_building bigint,
    value_total bigint,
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


ALTER TABLE "2024".role_foncier OWNER TO postgres;

ALTER TABLE ONLY "2024".role_foncier
    ADD CONSTRAINT role_foncier_pkey PRIMARY KEY (id_provinc);

CREATE INDEX r_geog ON "2024".role_foncier USING gist (geog);
CREATE INDEX r_geog_changed_entrance_aligned ON "2024".role_foncier USING btree (geog_changed_entrance_aligned);
CREATE INDEX r_geog_original ON "2024".role_foncier USING gist (geog);
CREATE INDEX r_id_provinc ON "2024".role_foncier USING btree (id_provinc);
CREATE INDEX r_mat18_building_id ON "2024".role_foncier USING btree (mat18_building_id);
CREATE INDEX role_foncier_code ON "2024".role_foncier USING btree (code_utilisation);
CREATE INDEX role_foncier_code_mun_idx ON "2024".role_foncier USING btree (code_mun);
CREATE INDEX role_foncier_is_ignored_idx ON "2024".role_foncier USING btree (is_ignored);
CREATE INDEX role_foncier_is_in_od_montreal_idx ON "2024".role_foncier USING btree (is_in_od_montreal);

ALTER TABLE ONLY "2024".role_foncier
    ADD CONSTRAINT role_foncier_code_utilisation FOREIGN KEY (code_utilisation) REFERENCES "2024".code_utilisation(code);

