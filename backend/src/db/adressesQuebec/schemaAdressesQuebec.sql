/* Streets (Linestring) */
CREATE TABLE aq_2024.aq_geo_aq_routes (
    ogc_fid integer NOT NULL,
    idrte character varying(32),
    version character varying(10),
    norte integer,
    clsrte character varying(45),
    clsfnction character varying(23),
    caractrte character varying(33),
    gamunnom character varying(49),
    drmunnom character varying(49),
    gaarrnom character varying(44),
    drarrnom character varying(44),
    gaodogener character varying(14),
    gaodoparti character varying(6),
    gaodospeci character varying(39),
    gaodoorien character varying(10),
    gaodoreclg character varying(55),
    gaododiscr character varying(21),
    gaodotopos character varying(1),
    drodogener character varying(14),
    drodoparti character varying(6),
    drodospeci character varying(39),
    drodoorien character varying(10),
    drodoreclg character varying(55),
    drododiscr character varying(21),
    drodotopos character varying(1),
    gaparite character varying(1),
    drparite character varying(1),
    gaminadr integer,
    gaminsuf character varying(3),
    gamaxadr integer,
    gamaxsuf character varying(3),
    drminadr integer,
    drminsuf character varying(3),
    drmaxadr integer,
    drmaxsuf character varying(3),
    gestion character varying(54),
    producteur character varying(9),
    idproduct character varying(32),
    qualif character varying(1),
    geog public.geography(LineString,4326)
);

CREATE SEQUENCE aq_2024.aq_geo_aq_routes_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE aq_2024.aq_geo_aq_routes_ogc_fid_seq OWNED BY aq_2024.aq_geo_aq_routes.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geo_aq_routes ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geo_aq_routes_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geo_aq_routes ADD CONSTRAINT aq_geo_aq_routes_pkey PRIMARY KEY (ogc_fid);
ALTER TABLE ONLY aq_2024.aq_geo_aq_routes ADD CONSTRAINT aq_geo_aq_routes_unique_idrte UNIQUE (idrte);
CREATE INDEX aq_geo_aq_routes_idrte_idx ON aq_2024.aq_geo_aq_routes USING btree (idrte);
CREATE INDEX aq_geo_aq_routes_wkb_geometry_geom_idx ON aq_2024.aq_geo_aq_routes USING gist (geog);

/* Postal codes (Point) */
CREATE TABLE aq_2024.aq_geo_aq_codes_postaux (
    ogc_fid integer NOT NULL,
    idcodpos character varying(32),
    version character varying(10),
    codpos character varying(6),
    nbadr integer,
    geog public.geography(Point,4326)
);

CREATE SEQUENCE aq_2024.aq_geo_aq_codes_postaux_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE aq_2024.aq_geo_aq_codes_postaux_ogc_fid_seq OWNED BY aq_2024.aq_geo_aq_codes_postaux.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geo_aq_codes_postaux ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geo_aq_codes_postaux_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geo_aq_codes_postaux ADD CONSTRAINT aq_geo_aq_codes_postaux_pkey PRIMARY KEY (ogc_fid);
CREATE INDEX aq_geo_aq_codes_postaux_wkb_geometry_geom_idx ON aq_2024.aq_geo_aq_codes_postaux USING gist (geog);

/* Addresses (Point) */
CREATE TABLE aq_2024.aq_geobati_aq_adresses (
    ogc_fid integer NOT NULL,
    idadr character varying(32),
    version character varying(10),
    statut character varying(3),
    datemodif date,
    nocivq integer,
    nocivqsuf character varying(5),
    seqodo integer,
    codemun character varying(5),
    codearr character varying(5),
    categorie character varying(4),
    nolot character varying(7),
    nosqnocivq integer,
    caractadr character varying(11),
    nbunite integer,
    idrte character varying(32),
    coterte character varying(1),
    qualif character varying(10),
    etat character varying(13),
    geog public.geography(Point,4326)
);

CREATE SEQUENCE aq_2024.aq_geobati_aq_adresses_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE aq_2024.aq_geobati_aq_adresses_ogc_fid_seq OWNED BY aq_2024.aq_geobati_aq_adresses.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geobati_aq_adresses ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geobati_aq_adresses_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_adresses ADD CONSTRAINT aq_geobati_aq_adresses_pkey PRIMARY KEY (ogc_fid);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_adresses ADD CONSTRAINT aq_geobati_aq_adresses_unique_idadr UNIQUE (idadr);
CREATE INDEX aq_geobati_aq_adresses_idadr_idx ON aq_2024.aq_geobati_aq_adresses USING btree (idadr);
CREATE INDEX aq_geobati_aq_adresses_idrte_idx ON aq_2024.aq_geobati_aq_adresses USING btree (idrte);
CREATE INDEX aq_geobati_aq_adresses_wkb_geometry_geom_idx ON aq_2024.aq_geobati_aq_adresses USING gist (geog);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_adresses ADD CONSTRAINT aq_geo_aq_routes_fk FOREIGN KEY (idrte) REFERENCES aq_2024.aq_geo_aq_routes(idrte);

/* Addresses no lot join table (cadastre) (No geometry) */
CREATE TABLE aq_2024.aq_geobati_aq_nolot_adresses (
    ogc_fid integer NOT NULL,
    version character varying(10),
    nolot character varying(7),
    idadr character varying(32),
    idunite character varying(32)
);

CREATE SEQUENCE aq_2024.aq_geobati_aq_nolot_adresses_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE aq_2024.aq_geobati_aq_nolot_adresses_ogc_fid_seq OWNED BY aq_2024.aq_geobati_aq_nolot_adresses.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geobati_aq_nolot_adresses ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geobati_aq_nolot_adresses_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_nolot_adresses ADD CONSTRAINT aq_geobati_aq_nolot_adresses_pkey PRIMARY KEY (ogc_fid);

/* Addresses postal codes join table (No geometry) */
CREATE TABLE aq_2024.aq_geobati_aq_cp_adresses (
    ogc_fid integer NOT NULL,
    version character varying(10),
    statut character varying(3),
    datemodif date,
    codpos character varying(6),
    idadr character varying(32),
    idunite character varying(32)
);

CREATE SEQUENCE aq_2024.aq_geobati_aq_cp_adresses_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;
ALTER SEQUENCE aq_2024.aq_geobati_aq_cp_adresses_ogc_fid_seq OWNED BY aq_2024.aq_geobati_aq_cp_adresses.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geobati_aq_cp_adresses ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geobati_aq_cp_adresses_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_cp_adresses ADD CONSTRAINT aq_geobati_aq_cp_adresses_pkey PRIMARY KEY (ogc_fid);

CREATE TABLE aq_2024.aq_geobati_aq_unites (
    ogc_fid integer NOT NULL,
    idunite character varying(32),
    idadr character varying(32),
    version character varying(10),
    statut character varying(3),
    datemodif date,
    nocivq integer,
    nocivqsuf character varying(3),
    nounite character varying(10),
    typeadr character varying(20),
    seqodo integer,
    codemun character varying(5),
    codearr character varying(5),
    categorie character varying(4),
    nolot character varying(7),
    nosqnocivq integer,
    caractadr character varying(11),
    idrte character varying(32),
    qualif character varying(10),
    etat character varying(13),
    geog public.geography(Point,4326)
);

CREATE SEQUENCE aq_2024.aq_geobati_aq_unites_ogc_fid_seq
    AS integer
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

ALTER SEQUENCE aq_2024.aq_geobati_aq_unites_ogc_fid_seq OWNED BY aq_2024.aq_geobati_aq_unites.ogc_fid;
ALTER TABLE ONLY aq_2024.aq_geobati_aq_unites ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geobati_aq_unites_ogc_fid_seq'::regclass);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_unites
    ADD CONSTRAINT aq_geobati_aq_unites_idunite_unique UNIQUE (idunite);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_unites
    ADD CONSTRAINT aq_geobati_aq_unites_pkey PRIMARY KEY (ogc_fid);
CREATE INDEX aq_geobati_aq_unites_idadr_idx ON aq_2024.aq_geobati_aq_unites USING btree (idadr);
CREATE INDEX aq_geobati_aq_unites_idunite_idx ON aq_2024.aq_geobati_aq_unites USING btree (idunite);
CREATE INDEX aq_geobati_aq_unites_wkb_geometry_geom_idx ON aq_2024.aq_geobati_aq_unites USING gist (geog);
ALTER TABLE ONLY aq_2024.aq_geobati_aq_unites
    ADD CONSTRAINT aq_adresses_unites_fk FOREIGN KEY (idadr) REFERENCES aq_2024.aq_geobati_aq_adresses(idadr);

