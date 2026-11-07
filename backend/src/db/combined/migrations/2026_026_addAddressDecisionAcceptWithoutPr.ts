import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `accept_without_pr` action on a RQA address without property registry address: combined at its RQA point,
 * without the property registry as source.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN
                ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa', 'accept_without_pr'))
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE action = 'accept_without_pr'`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa'))
    `);
};
