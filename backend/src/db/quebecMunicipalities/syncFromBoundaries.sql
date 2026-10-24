-- Sync the MRCs, municipalities, arrondissements, regions and metropolitan communities tables with the
-- "Découpages administratifs" GPKG layers (mrc_s, munic_s, arron_s, regio_s, comet_s), which are the source of truth for the list of territories and their boundaries.
-- Columns filled only by the Répertoire des municipalités CSV import (contacts, officials, etc.) are kept.
-- Territories absent from the GPKG are deleted (ex: merged municipalities), unless combined streets still reference them.
-- A territory can span several rows in a layer: all its parts are merged (holes are kept).
--
-- Usage: psql -1 -v schema=... -v staging=... -v combined_schema=... -v combined_streets=... -v mrcs=... -v municipalities=... -v boroughs=... -v regions=... -v metropolitan_communities=... -f syncFromBoundaries.sql
-- (staging is the schema where the GPKG layers were loaded)

SET search_path = :"staging", :"schema", public;

CREATE TEMP TABLE gpkg_mrcs ON COMMIT DROP AS
SELECT mrs_co_mrc::int AS geographic_code,
    -- Code used by the Répertoire des municipalités CSV, ex: 14 -> AR140, 372 -> AR372
    'AR' || rpad(mrs_co_mrc, 3, '0') AS code,
    min(mrs_nm_mrc) AS name,
    min(mrs_nm_reg) || ' (' || min(mrs_co_reg) || ')' AS region,
    ST_Multi(ST_Union(geom))::geography AS geog
FROM mrc_s GROUP BY mrs_co_mrc;

CREATE TEMP TABLE gpkg_municipalities ON COMMIT DROP AS
SELECT mus_co_geo AS code,
    min(mus_nm_mun) AS name,
    min(mus_co_mrc)::int AS mrc_geographic_code,
    min(mus_nm_reg) || ' (' || min(mus_co_reg) || ')' AS region,
    min(mus_nm_com) AS metropolitan_community,
    ST_Multi(ST_Union(geom))::geography AS geog
FROM munic_s GROUP BY mus_co_geo;

-- arron_s only has the municipality name: the municipality is the one containing the arrondissement
CREATE TEMP TABLE gpkg_boroughs ON COMMIT DROP AS
SELECT b.code, b.name, m.code AS municipality_code, m.name AS municipality_name, b.geog
FROM (
    SELECT ars_co_arr AS code, min(ars_nm_arr) AS name, ST_Multi(ST_Union(geom)) AS geom,
        ST_Multi(ST_Union(geom))::geography AS geog
    FROM arron_s GROUP BY ars_co_arr
) b
LEFT JOIN gpkg_municipalities m ON ST_Covers(m.geog::geometry, ST_PointOnSurface(b.geom));

INSERT INTO :"mrcs" (code, geographic_code, name, region, geog)
SELECT code, geographic_code, name, region, geog FROM gpkg_mrcs
ON CONFLICT (code) DO UPDATE SET geographic_code = EXCLUDED.geographic_code, name = EXCLUDED.name, geog = EXCLUDED.geog;

INSERT INTO :"municipalities" (code, code_int, name, administrative_region, metropolitan_community, mrc_id, geog)
SELECT g.code, g.code::int, g.name, g.region, g.metropolitan_community, r.id, g.geog
FROM gpkg_municipalities g LEFT JOIN :"mrcs" r ON r.geographic_code = g.mrc_geographic_code
ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, mrc_id = EXCLUDED.mrc_id, geog = EXCLUDED.geog;

INSERT INTO :"boroughs" (code, name, municipality_code, municipality_name, municipality_id, geog)
SELECT g.code, g.name, g.municipality_code, g.municipality_name, m.id, g.geog
FROM gpkg_boroughs g LEFT JOIN :"municipalities" m ON m.code = g.municipality_code
ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, municipality_code = EXCLUDED.municipality_code,
    municipality_name = EXCLUDED.municipality_name, municipality_id = EXCLUDED.municipality_id, geog = EXCLUDED.geog;

-- Territories absent from the GPKG but still referenced by combined streets are kept: their streets
-- must first be moved to the new territory (ex: municipal merger)
SELECT 'kept arrondissement (has combined streets): ' || b.code || ' ' || b.name AS change
FROM :"boroughs" b
WHERE NOT EXISTS (SELECT 1 FROM gpkg_boroughs g WHERE g.code = b.code)
    AND EXISTS (SELECT 1 FROM :"combined_schema".:"combined_streets" s WHERE s.borough_code = b.code);

SELECT 'kept municipality (has combined streets): ' || m.code || ' ' || m.name AS change
FROM :"municipalities" m
WHERE NOT EXISTS (SELECT 1 FROM gpkg_municipalities g WHERE g.code = m.code)
    AND EXISTS (SELECT 1 FROM :"combined_schema".:"combined_streets" s WHERE s.municipality_code = m.code_int);

-- Deletions after upserts, from children to parents, so that foreign keys are reassigned first
DELETE FROM :"boroughs" b WHERE NOT EXISTS (SELECT 1 FROM gpkg_boroughs g WHERE g.code = b.code)
    AND NOT EXISTS (SELECT 1 FROM :"combined_schema".:"combined_streets" s WHERE s.borough_code = b.code)
RETURNING 'deleted arrondissement: ' || b.code || ' ' || b.name AS change;

DELETE FROM :"municipalities" m WHERE NOT EXISTS (SELECT 1 FROM gpkg_municipalities g WHERE g.code = m.code)
    AND NOT EXISTS (SELECT 1 FROM :"combined_schema".:"combined_streets" s WHERE s.municipality_code = m.code_int)
RETURNING 'deleted municipality: ' || m.code || ' ' || m.name AS change;

-- Only MRCs (AR codes) are synced: other rows of the CSV (ex: metropolitan communities CM...) are kept
DELETE FROM :"mrcs" r WHERE r.code LIKE 'AR%' AND NOT EXISTS (SELECT 1 FROM gpkg_mrcs g WHERE g.code = r.code)
RETURNING 'deleted MRC: ' || r.code || ' ' || r.name AS change;

-- Regions and metropolitan communities: independent from the other tables (no foreign keys)
INSERT INTO :"regions" (code, name, geog)
SELECT res_co_reg, min(res_nm_reg), ST_Multi(ST_Union(geom))::geography FROM regio_s GROUP BY res_co_reg
ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, geog = EXCLUDED.geog;
DELETE FROM :"regions" r WHERE NOT EXISTS (SELECT 1 FROM regio_s g WHERE g.res_co_reg = r.code)
RETURNING 'deleted region: ' || r.code || ' ' || r.name AS change;

INSERT INTO :"metropolitan_communities" (code, name, geog)
SELECT cms_co_com, min(cms_nm_com), ST_Multi(ST_Union(geom))::geography FROM comet_s GROUP BY cms_co_com
ON CONFLICT (code) DO UPDATE SET name = EXCLUDED.name, geog = EXCLUDED.geog;
DELETE FROM :"metropolitan_communities" c WHERE NOT EXISTS (SELECT 1 FROM comet_s g WHERE g.cms_co_com = c.code)
RETURNING 'deleted metropolitan community: ' || c.code || ' ' || c.name AS change;

SELECT (SELECT count(*) FROM :"regions") AS regions,
    (SELECT count(*) FROM :"metropolitan_communities") AS metropolitan_communities,
    (SELECT count(*) FROM :"mrcs" WHERE geographic_code IS NOT NULL) AS mrcs,
    (SELECT count(*) FROM :"municipalities") AS municipalities,
    (SELECT count(*) FROM :"boroughs") AS arrondissements;

-- Boundary check: municipalities dissolved by MRC should match the MRC boundary. Differences above
-- 100 m² point to municipal boundaries that need to be fixed (gaps, overlaps or wrong MRC).
SELECT g.geographic_code, g.name AS mrc,
    round(ST_Area(ST_SymDifference(u.geom, g.geog::geometry)::geography)) AS difference_m2
FROM gpkg_mrcs g
JOIN (
    SELECT mrc_geographic_code, ST_Union(geog::geometry) AS geom FROM gpkg_municipalities GROUP BY mrc_geographic_code
) u ON u.mrc_geographic_code = g.geographic_code
WHERE ST_Area(ST_SymDifference(u.geom, g.geog::geometry)::geography) > 100
ORDER BY difference_m2 DESC;
