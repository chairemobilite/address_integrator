import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** Actions of the decisions table before the one accepting a RQA address on another street name */
const OTHER_ACTIONS = `'accept_osm_but_update_pr', 'postpone', 'unit', 'suffix', 'keep', 'accept_rqa',
                 'accept_without_pr', 'accept_out_of_sequence'`;

/**
 * `accept_rqa_street` action on a property registry address missing in the RQA on its street: the RQA address
 * `accepted_rqa_id` (its `identifiant_unique_adresse`), with the same civic number on another street name, is its
 * RQA address, and the address is combined on the RQA street name: the street name is wrong in the property
 * registry (e.g. Chemin MARCONI for Chemin du Marconi). `accepted_rqa_id` is required with this action as with
 * `accept_rqa`.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('accept_rqa_street', ${OTHER_ACTIONS})),
            DROP CONSTRAINT ${decisionsTable}_accepted_rqa_id_check,
            ADD CONSTRAINT ${decisionsTable}_accepted_rqa_id_check
                CHECK ((COALESCE(action, '') IN ('accept_rqa', 'accept_rqa_street')) = (accepted_rqa_id IS NOT NULL))
    `);
};

/**
 * The decisions accepting a RQA address on another street name lose their action: their reports and their moved
 * point are kept, those without them are deleted.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        DELETE FROM ${decisionsTable}
        WHERE action = 'accept_rqa_street' AND NOT report AND NOT report_mamh AND moved_geog IS NULL
            AND forced_osm_id IS NULL
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_accepted_rqa_id_check,
            DROP CONSTRAINT ${decisionsTable}_action_check
    `);
    await knex.raw(`
        UPDATE ${decisionsTable} SET action = NULL, accepted_rqa_id = NULL WHERE action = 'accept_rqa_street'
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN (${OTHER_ACTIONS})),
            ADD CONSTRAINT ${decisionsTable}_accepted_rqa_id_check
                CHECK ((action IS NOT DISTINCT FROM 'accept_rqa') = (accepted_rqa_id IS NOT NULL))
    `);
};
