import { Knex } from 'knex';

// This migration can take some time when data already exists: it took ~ 2 min in 2025.

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_SCHEMA) {
    throw new Error('DB_ADRESSES_QUEBEC_SCHEMA is not set');
}

const aqRoutesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const aqAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES;
const aqSchema = process.env.DB_ADRESSES_QUEBEC_SCHEMA;
const viewName = 'aq_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create materialized view for unique street names by municipality code with array of route IDs and address counts
    // Using the new street_name_left/right and code_int_left/right columns for much better performance
    await knex.raw(`
        CREATE MATERIALIZED VIEW ${viewName} AS
        WITH left_side_streets AS (
            SELECT 
                r.idrte as route_id,
                r.street_name_left as street_name,
                r.code_int_left as municipality_code
            FROM "${aqSchema}"."${aqRoutesTableName}" r
            WHERE 
                r.street_name_left IS NOT NULL
                AND r.street_name_left != ''
                AND r.code_int_left IS NOT NULL
        ),
        right_side_streets AS (
            SELECT 
                r.idrte as route_id,
                r.street_name_right as street_name,
                r.code_int_right as municipality_code
            FROM "${aqSchema}"."${aqRoutesTableName}" r
            WHERE 
                r.street_name_right IS NOT NULL 
                AND r.street_name_right != ''
                AND r.code_int_right IS NOT NULL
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

    // Create GIN index on idrtes array for fast array queries
    await knex.raw(`
        CREATE INDEX idx_${viewName}_idrtes 
        ON ${viewName} USING GIN (idrtes);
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

    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${viewName}_idrtes;
    `);

    // Drop the materialized view
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${aqSchema}".${viewName};`);
};
