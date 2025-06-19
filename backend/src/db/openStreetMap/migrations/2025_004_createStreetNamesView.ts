import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;
const viewName = 'openstreetmap_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create view for unique street names by municipality code with array of street IDs and alternative names
    await knex.raw(`
        CREATE VIEW ${viewName} AS
        WITH street_alt_names AS (
            SELECT 
                id,
                osm_id,
                municipality_code,
                name,
                CASE 
                    WHEN alt_name IS NULL THEN ARRAY[]::text[]
                    ELSE regexp_split_to_array(alt_name, E';\\\\s*')
                END AS split_alt_names
            FROM ${streetsTableName}
            WHERE 
                municipality_code IS NOT NULL
                AND name IS NOT NULL
                AND name != ''
        ),
        alt_names_unnested AS (
            SELECT
                municipality_code,
                name,
                id,
                osm_id,
                unnest(split_alt_names) AS alt_name
            FROM street_alt_names
            WHERE array_length(split_alt_names, 1) > 0
        ),
        alt_names_filtered AS (
            SELECT
                municipality_code,
                name,
                array_agg(DISTINCT alt_name) AS alt_names
            FROM alt_names_unnested
            WHERE alt_name != ''
            GROUP BY municipality_code, name
        )
        SELECT
            s.municipality_code,
            s.name AS street_name,
            array_agg(s.osm_id) AS osm_ids,
            COALESCE(a.alt_names, ARRAY[]::text[]) AS alt_names
        FROM street_alt_names s
        LEFT JOIN alt_names_filtered a ON s.municipality_code = a.municipality_code AND s.name = a.name
        GROUP BY s.municipality_code, s.name, a.alt_names
        ORDER BY s.municipality_code, s.name;
    `);

    // Create indexes to improve query performance
    await knex.raw(`
        CREATE INDEX idx_${streetsTableName}_name_municipality 
        ON ${streetsTableName} (name, municipality_code)
        WHERE name IS NOT NULL AND name != '' AND municipality_code IS NOT NULL;
    `);

    await knex.raw(`
        CREATE INDEX idx_${streetsTableName}_alt_name 
        ON ${streetsTableName} (alt_name)
        WHERE alt_name IS NOT NULL AND alt_name != '';
    `);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Drop the indexes
    await knex.raw(`DROP INDEX IF EXISTS idx_${streetsTableName}_name_municipality;`);
    await knex.raw(`DROP INDEX IF EXISTS idx_${streetsTableName}_alt_name;`);

    // Drop the view
    await knex.raw(`DROP VIEW IF EXISTS ${viewName};`);
};
