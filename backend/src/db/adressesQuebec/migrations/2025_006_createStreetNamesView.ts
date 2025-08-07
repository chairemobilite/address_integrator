import { Knex } from 'knex';

// This migration can take a long time when data already exists: it took 3 h 20 min in 2025.

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_SCHEMA) {
    throw new Error('DB_ADRESSES_QUEBEC_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set');
}

const aqRoutesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const aqAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES;
const municipalitiesTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;
const aqSchema = process.env.DB_ADRESSES_QUEBEC_SCHEMA;
const municipalitiesSchema = process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA;
const viewName = 'aq_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create materialized view for unique street names by municipality code with array of route IDs and address counts
    await knex.raw(`
        CREATE MATERIALIZED VIEW ${viewName} AS
        WITH left_side_streets AS (
            SELECT 
                r.idrte as route_id,
                REPLACE(
                    TRIM(
                        CASE WHEN r.gaodogener != '' AND r.gaodogener IS NOT NULL THEN r.gaodogener ELSE '' END
                        || CASE WHEN r.gaodoparti != '' AND r.gaodoparti IS NOT NULL THEN (' ' || r.gaodoparti) ELSE '' END
                        || CASE WHEN r.gaodospeci != '' AND r.gaodospeci IS NOT NULL THEN (' ' || r.gaodospeci) ELSE '' END
                        || CASE WHEN r.gaodoorien != '' AND r.gaodoorien IS NOT NULL THEN (' ' || r.gaodoorien) ELSE '' END
                    )
                    || CASE WHEN r.gaododiscr != '' AND r.gaododiscr IS NOT NULL THEN (' (' || r.gaododiscr || ')') ELSE '' END, 
                    ''' ', ''''
                ) as street_name,
                m.code_int as municipality_code
            FROM "${aqSchema}"."${aqRoutesTableName}" r
            JOIN "${municipalitiesSchema}"."${municipalitiesTableName}" m
            ON ST_Intersects(r.geog::geometry, m.geog::geometry)
            WHERE 
                r.gaodoreclg IS NOT NULL
                AND r.gaodoreclg != ''
                AND m.code_int IS NOT NULL
        ),
        right_side_streets AS (
            SELECT 
                r.idrte as route_id,
                REPLACE(
                    TRIM(
                        CASE WHEN r.drodogener != '' AND r.drodogener IS NOT NULL THEN r.drodogener ELSE '' END
                        || CASE WHEN r.drodoparti != '' AND r.drodoparti IS NOT NULL THEN (' ' || r.drodoparti) ELSE '' END
                        || CASE WHEN r.drodospeci != '' AND r.drodospeci IS NOT NULL THEN (' ' || r.drodospeci) ELSE '' END
                        || CASE WHEN r.drodoorien != '' AND r.drodoorien IS NOT NULL THEN (' ' || r.drodoorien) ELSE '' END
                    )
                    || CASE WHEN r.drododiscr != '' AND r.drododiscr IS NOT NULL THEN (' (' || r.drododiscr || ')') ELSE '' END, 
                    ''' ', ''''
                ) as street_name,
                m.code_int as municipality_code
            FROM "${aqSchema}"."${aqRoutesTableName}" r
            JOIN "${municipalitiesSchema}"."${municipalitiesTableName}" m
            ON ST_Intersects(r.geog::geometry, m.geog::geometry)
            WHERE 
                r.drodoreclg IS NOT NULL 
                AND r.drodoreclg != ''
                AND m.code_int IS NOT NULL
        ),
        combined_streets AS (
            SELECT * FROM left_side_streets
            UNION ALL
            SELECT * FROM right_side_streets
        ),
        streets_with_addresses AS (
            SELECT 
                cs.municipality_code,
                cs.street_name,
                cs.route_id,
                COUNT(DISTINCT a.ogc_fid) as address_count_for_route,
                ST_Y(ST_PointN(r.geog::geometry, 1)) as first_latitude,
                ST_X(ST_PointN(r.geog::geometry, 1)) as first_longitude
            FROM combined_streets cs
            LEFT JOIN "${aqSchema}"."${aqAddressesTableName}" a ON cs.route_id = a.idrte
            LEFT JOIN "${aqSchema}"."${aqRoutesTableName}" r ON cs.route_id = r.idrte
            GROUP BY cs.municipality_code, cs.street_name, cs.route_id, r.geog
        )
        SELECT
            municipality_code,
            street_name,
            array_agg(DISTINCT route_id) AS idrtes,
            SUM(address_count_for_route)::INTEGER as address_count,
            (ARRAY_AGG(first_latitude) FILTER (WHERE first_latitude IS NOT NULL))[1] as latitude,
            (ARRAY_AGG(first_longitude) FILTER (WHERE first_longitude IS NOT NULL))[1] as longitude
        FROM streets_with_addresses
        GROUP BY municipality_code, street_name
        ORDER BY municipality_code, street_name;
    `);

    // Create indexes on the materialized view for better query performance
    await knex.raw(`
        CREATE INDEX idx_${viewName}_municipality_code 
        ON "${aqSchema}".${viewName} (municipality_code);
    `);

    await knex.raw(`
        CREATE INDEX idx_${viewName}_street_name 
        ON "${aqSchema}".${viewName} (street_name);
    `);

    // Create indexes to improve source table query performance
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${aqRoutesTableName}_left_street_name 
        ON "${aqSchema}"."${aqRoutesTableName}" (gaodoreclg)
        WHERE gaodoreclg IS NOT NULL AND gaodoreclg != '';
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${aqRoutesTableName}_right_street_name 
        ON "${aqSchema}"."${aqRoutesTableName}" (drodoreclg)
        WHERE drodoreclg IS NOT NULL AND drodoreclg != '';
    `);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Drop the materialized view indexes
    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${viewName}_code;
    `);

    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${viewName}_street_name;
    `);

    // Drop the source table indexes
    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${aqRoutesTableName}_left_street_name;
    `);

    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${aqRoutesTableName}_right_street_name;
    `);

    // Drop the materialized view
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${aqSchema}".${viewName};`);
};
