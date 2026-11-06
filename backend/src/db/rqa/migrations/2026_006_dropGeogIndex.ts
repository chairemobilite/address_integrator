import { Knex } from 'knex';

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

const addressesTableName = process.env.DB_RQA_TABLE_ADDRESSES;
const rqaSchema = process.env.DB_RQA_SCHEMA;

/**
 * No query filters the RQA addresses by their point (geog): the map reads the combined addresses.
 * The GiST index of geog is dropped; down recreates it for a spatial query.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP INDEX IF EXISTS "${rqaSchema}"."${addressesTableName}_geog_index"`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS "${addressesTableName}_geog_index"
        ON "${rqaSchema}"."${addressesTableName}" USING gist (geog)
    `);
};
