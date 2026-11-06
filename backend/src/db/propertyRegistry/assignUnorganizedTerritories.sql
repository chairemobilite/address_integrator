-- The property registry groups the units of the unorganized territories of a MRC under a NRxxx code_mun, without
-- code_int: each NRxxx unit, and its addresses, get the code_int of the municipality boundary (unorganized territory
-- or municipality) containing its point, so that the property registry views and the street validation see it.
--
-- Usage: psql -1 -v schema=... -v table=... -v addresses=... -v municipalities_schema=... -v municipalities=...
--     -f assignUnorganizedTerritories.sql

-- The territory polygons are huge: subdivided, the spatial index filters the parts near each unit. 256 vertices
-- per part is the PostGIS default of ST_Subdivide.
CREATE TEMP TABLE municipality_parts ON COMMIT DROP AS
SELECT code_int, ST_Subdivide(geog::geometry, 256) AS geom
FROM :"municipalities_schema".:"municipalities"
WHERE geog IS NOT NULL;
CREATE INDEX ON municipality_parts USING gist (geom);
ANALYZE municipality_parts;

UPDATE :"schema".:"table" pr
SET code_int = (SELECT min(p.code_int) FROM municipality_parts p WHERE ST_Covers(p.geom, pr.geog::geometry))
WHERE pr.code_mun LIKE 'NR%';

UPDATE :"schema".:"addresses" a
SET code_int = pr.code_int
FROM :"schema".:"table" pr
WHERE pr.id_provinc = a.id_provinc AND pr.code_mun LIKE 'NR%';

SELECT count(*) AS nr_units, count(code_int) AS with_code_int
FROM :"schema".:"table"
WHERE code_mun LIKE 'NR%';
