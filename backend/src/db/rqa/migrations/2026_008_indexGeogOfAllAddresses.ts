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
 * GiST index of the point (geog) of all the RQA addresses, replacing the one of the addresses without `date_fin`: an
 * address ends when its `date_fin` is past (`is_ended_sql` in the backend), a condition using `now()`, which a
 * partial index cannot hold. The ended addresses are few (about 0.1% of the 2026 version), so the index keeps
 * about the same size.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS "${addressesTableName}_geog_index"
        ON "${rqaSchema}"."${addressesTableName}" USING gist (geog)
    `);
    await knex.raw(
        `DROP INDEX IF EXISTS "${rqaSchema}"."${addressesTableName}_current_geog_index"`
    );
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS "${addressesTableName}_current_geog_index"
        ON "${rqaSchema}"."${addressesTableName}" USING gist (geog) WHERE date_fin IS NULL
    `);
    await knex.raw(`DROP INDEX IF EXISTS "${rqaSchema}"."${addressesTableName}_geog_index"`);
};
