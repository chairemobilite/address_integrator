import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `accept_rqa` action on a property registry address whose unit point is on the wrong lot: the RQA address
 * `accepted_rqa_id` (its `identifiant_unique_adresse`) is on the right point, the point of the property registry
 * unit is to correct in the corrected property registry of the Chaire Mobilité (not the official MAMH property
 * registry, which has its points at the centroid of the lot). `accepted_rqa_id` is required with this action only.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa')),
            ADD COLUMN accepted_rqa_id text,
            ADD CONSTRAINT ${decisionsTable}_accepted_rqa_id_check
                CHECK ((action IS NOT DISTINCT FROM 'accept_rqa') = (accepted_rqa_id IS NOT NULL))
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE action = 'accept_rqa'`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_accepted_rqa_id_check,
            DROP COLUMN accepted_rqa_id,
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm', 'keep'))
    `);
};
