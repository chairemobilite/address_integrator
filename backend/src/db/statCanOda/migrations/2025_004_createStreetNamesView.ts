import { Knex } from 'knex';

// This migration can take a long time when data already exists: it took 3 hr 30 min in 2025.

if (!process.env.DB_STAT_CAN_ODA_TABLE) {
    throw new Error('DB_STAT_CAN_ODA_TABLE is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

if (!process.env.DB_STAT_CAN_ODA_SCHEMA) {
    throw new Error('DB_STAT_CAN_ODA_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set');
}

const statCanOdaTableName = process.env.DB_STAT_CAN_ODA_TABLE;
const municipalitiesTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;
const statCanOdaSchema = process.env.DB_STAT_CAN_ODA_SCHEMA;
const municipalitiesSchema = process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA;
const viewName = 'oda_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create view for unique street names by municipality code with array of street IDs
    await knex.raw(`
        CREATE MATERIALIZED VIEW "${statCanOdaSchema}"."${viewName}" AS
        WITH spatial_join AS (
            SELECT 
                s.id,
                s.full_street_name,
                m.code_int as municipality_code
            FROM "${statCanOdaSchema}"."${statCanOdaTableName}" s
            JOIN "${municipalitiesSchema}"."${municipalitiesTableName}" m
            ON ST_Intersects(s.geog::geometry, m.geog::geometry)
            WHERE 
                s.full_street_name IS NOT NULL 
                AND s.full_street_name != ''
                AND m.code_int IS NOT NULL
        )
        SELECT
            municipality_code,
            full_street_name as street_name,
            array_agg(id) AS street_ids
        FROM spatial_join
        GROUP BY municipality_code, full_street_name
        ORDER BY municipality_code, full_street_name;
    `);

    // Create indexes to improve query performance
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_street_name 
        ON "${statCanOdaSchema}"."${viewName}" (street_name);
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_code 
        ON "${statCanOdaSchema}"."${viewName}" (municipality_code);
    `);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Drop the index
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_street_name;`);
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_code;`);

    // Drop the view
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${statCanOdaSchema}"."${viewName}";`);
};
