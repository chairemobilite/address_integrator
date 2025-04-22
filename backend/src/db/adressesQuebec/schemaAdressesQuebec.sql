/* This table should not be migrated or setup here, it should already exist outside this */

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

ALTER TABLE aq_2024.aq_geo_aq_routes_ogc_fid_seq OWNER TO postgres;

ALTER SEQUENCE aq_2024.aq_geo_aq_routes_ogc_fid_seq OWNED BY aq_2024.aq_geo_aq_routes.ogc_fid;

ALTER TABLE ONLY aq_2024.aq_geo_aq_routes ALTER COLUMN ogc_fid SET DEFAULT nextval('aq_2024.aq_geo_aq_routes_ogc_fid_seq'::regclass);

ALTER TABLE ONLY aq_2024.aq_geo_aq_routes
    ADD CONSTRAINT aq_geo_aq_routes_pkey PRIMARY KEY (ogc_fid);

ALTER TABLE ONLY aq_2024.aq_geo_aq_routes
    ADD CONSTRAINT aq_geo_aq_routes_unique_idrte UNIQUE (idrte);

CREATE INDEX aq_geo_aq_routes_idrte_idx ON aq_2024.aq_geo_aq_routes USING btree (idrte);
CREATE INDEX aq_geo_aq_routes_wkb_geometry_geom_idx ON aq_2024.aq_geo_aq_routes USING gist (geog);
