import { Knex } from 'knex';

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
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
const municipalitiesTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;
const aqSchema = process.env.DB_ADRESSES_QUEBEC_SCHEMA;
const municipalitiesSchema = process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA;
const viewName = 'adresses_quebec_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create view for unique street names by municipality code with array of route IDs
    await knex.raw(`
        CREATE VIEW ${viewName} AS
        WITH left_side_streets AS (
            SELECT 
                idrte as route_id,
                gaodoreclg as street_name,
                code_int as municipality_code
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
                idrte as route_id,
                drodoreclg as street_name,
                code_int as municipality_code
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
        )
        SELECT
            municipality_code,
            street_name,
            array_agg(DISTINCT route_id) AS idrtes
        FROM combined_streets
        GROUP BY municipality_code, street_name
        ORDER BY municipality_code, street_name;
    `);

    // Create indexes to improve query performance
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
    // Drop the indexes
    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${aqRoutesTableName}_left_street_name;
    `);

    await knex.raw(`
        DROP INDEX IF EXISTS "${aqSchema}".idx_${aqRoutesTableName}_right_street_name;
    `);

    // Drop the view
    await knex.raw(`DROP VIEW IF EXISTS "${aqSchema}".${viewName};`);
};
