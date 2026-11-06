import { Knex } from 'knex';

if (!process.env.DB_DGEQ_TABLE_ODONYMS) {
    throw new Error('DB_DGEQ_TABLE_ODONYMS is not set');
}

if (!process.env.DB_DGEQ_TABLE_ADDRESSES) {
    throw new Error('DB_DGEQ_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

const odonymsTableName = process.env.DB_DGEQ_TABLE_ODONYMS;
const addressesTableName = process.env.DB_DGEQ_TABLE_ADDRESSES;
const dgeqSchema = process.env.DB_DGEQ_SCHEMA;

/**
 * The street names view migration (2025_005) also indexed odonyms.no_sequence_municipality and
 * addresses.no_sequence_odonym, already indexed by the tables migration (2025_002): its copies
 * are dropped.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${odonymsTableName}_municipality`);
    await knex.raw(`DROP INDEX IF EXISTS "${dgeqSchema}".idx_${addressesTableName}_odonym`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${odonymsTableName}_municipality
        ON "${dgeqSchema}"."${odonymsTableName}" (no_sequence_municipality)
    `);
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${addressesTableName}_odonym
        ON "${dgeqSchema}"."${addressesTableName}" (no_sequence_odonym)
    `);
};
