import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `accept_out_of_sequence` action on a property registry address whose civic number is out of the sequence of its
 * street (see `matched_addresses/sequence.rs` in the backend): its street name, civic number and point are right
 * after all, it is combined.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN
                ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa', 'accept_without_pr',
                 'accept_out_of_sequence'))
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE action = 'accept_out_of_sequence'`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN
                ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa', 'accept_without_pr'))
    `);
};
