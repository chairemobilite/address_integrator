import { Knex } from 'knex';

// This migration can take a long time when data already exists: it took 3 hr 27 min in 2025.

if (!process.env.DB_DGEQ_TABLE_ODONYMS) {
    throw new Error('DB_DGEQ_TABLE_ODONYMS is not set');
}

if (!process.env.DB_DGEQ_TABLE_MUNICIPALITIES) {
    throw new Error('DB_DGEQ_TABLE_MUNICIPALITIES is not set');
}

if (!process.env.DB_DGEQ_TABLE_ADDRESSES) {
    throw new Error('DB_DGEQ_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

const odonymsTableName = process.env.DB_DGEQ_TABLE_ODONYMS;
const municipalitiesTableName = process.env.DB_DGEQ_TABLE_MUNICIPALITIES;
const addressesTableName = process.env.DB_DGEQ_TABLE_ADDRESSES;
const dgeqSchema = process.env.DB_DGEQ_SCHEMA;
const viewName = 'dgeq_street_names_by_municipality_code';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create materialized view for unique street names by municipality code with address counts
    await knex.raw(`
        CREATE MATERIALIZED VIEW "${dgeqSchema}".${viewName} AS
        SELECT
            m.code_int as municipality_code,
            o.full_name_normal as street_name,
            o.no_sequence as dgeq_odonym_no_sequence,
            COUNT(a.no_sequence)::INTEGER as address_count
        FROM "${dgeqSchema}"."${odonymsTableName}" o
        INNER JOIN "${dgeqSchema}"."${municipalitiesTableName}" m ON o.no_sequence_municipality = m.no_sequence
        LEFT JOIN "${dgeqSchema}"."${addressesTableName}" a ON o.no_sequence = a.no_sequence_odonym
        WHERE m.code_int IS NOT NULL 
          AND o.full_name_normal IS NOT NULL 
          AND o.full_name_normal != ''
        GROUP BY m.code_int, o.full_name_normal, o.no_sequence
        ORDER BY municipality_code, street_name;
    `);

    // Create indexes on the materialized view for better query performance
    await knex.raw(`
        CREATE INDEX idx_${viewName}_code 
        ON "${dgeqSchema}".${viewName} (municipality_code);
    `);

    await knex.raw(`
        CREATE INDEX idx_${viewName}_street_name 
        ON "${dgeqSchema}".${viewName} (street_name);
    `);

    await knex.raw(`
        CREATE INDEX idx_${viewName}_dgeq_odonym_no_seq
        ON "${dgeqSchema}".${viewName} (dgeq_odonym_no_sequence);
    `);

    // Create indexes to improve source table query performance
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${odonymsTableName}_full_name_normal 
        ON "${dgeqSchema}"."${odonymsTableName}" (full_name_normal)
        WHERE full_name_normal IS NOT NULL AND full_name_normal != '';
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${odonymsTableName}_municipality 
        ON "${dgeqSchema}"."${odonymsTableName}" (no_sequence_municipality);
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${addressesTableName}_odonym 
        ON "${dgeqSchema}"."${addressesTableName}" (no_sequence_odonym);
    `);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Drop the materialized view indexes
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${viewName}_code;`);
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${viewName}_street_name;`);
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${viewName}_dgeq_odonym_no_seq;`);

    // Drop the source table indexes
    await knex.raw(
        `DROP INDEX IF EXISTS "${dgeqSchema}".idx_${odonymsTableName}_full_name_normal;`
    );
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${odonymsTableName}_municipality;`);
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${addressesTableName}_odonym;`);

    // Drop the materialized view
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${dgeqSchema}".${viewName};`);
};
