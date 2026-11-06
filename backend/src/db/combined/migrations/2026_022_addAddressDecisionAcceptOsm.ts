import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `accept_osm` action on a property registry address of a combined address: the OSM address
 * `accepted_osm_id` (e.g. `node/123`) is on the right point and the point of the property registry unit is
 * wrong. The correction is reported to the corrected property registry of the Chaire Mobilité (the official
 * MAMH property registry has its points at the centroid of the lot). `accepted_osm_id` keeps the link with the
 * OSM element, required with this action only.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('ignore', 'postpone', 'unit', 'suffix', 'accept_osm')),
            ADD COLUMN accepted_osm_id text,
            ADD CONSTRAINT ${decisionsTable}_accepted_osm_id_check
                CHECK ((action IS NOT DISTINCT FROM 'accept_osm') = (accepted_osm_id IS NOT NULL))
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE action = 'accept_osm'`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_accepted_osm_id_check,
            DROP COLUMN accepted_osm_id,
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('ignore', 'postpone', 'unit', 'suffix'))
    `);
};
