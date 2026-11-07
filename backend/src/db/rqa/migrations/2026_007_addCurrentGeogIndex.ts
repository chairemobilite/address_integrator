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
 * GiST index of the point (geog) of the current RQA addresses (without `date_fin`): the address validation reads the
 * RQA addresses of the map view, to show those missing in the property registry.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS "${addressesTableName}_current_geog_index"
        ON "${rqaSchema}"."${addressesTableName}" USING gist (geog) WHERE date_fin IS NULL
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(
        `DROP INDEX IF EXISTS "${rqaSchema}"."${addressesTableName}_current_geog_index"`
    );
};
