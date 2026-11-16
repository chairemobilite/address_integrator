import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** Actions of the decisions table other than the one accepting the point of an OSM address */
const OTHER_ACTIONS = `'postpone', 'unit', 'suffix', 'keep', 'accept_rqa', 'accept_without_pr',
                 'accept_out_of_sequence'`;

/**
 * Rename the action accepting the point of an OSM address, in the rows and in the constraints of the decisions
 * table
 * @param knex Knex instance
 * @param from Current name of the action
 * @param to Name of the action after the change
 */
const renameAction = async (knex: Knex, from: string, to: string): Promise<void> => {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            DROP CONSTRAINT ${decisionsTable}_accepted_osm_id_check
    `);
    await knex.raw(`UPDATE ${decisionsTable} SET action = ? WHERE action = ?`, [to, from]);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN ('${to}', ${OTHER_ACTIONS})),
            ADD CONSTRAINT ${decisionsTable}_accepted_osm_id_check
                CHECK ((action IS NOT DISTINCT FROM '${to}') = (accepted_osm_id IS NOT NULL))
    `);
};

/**
 * The `accept_osm` action becomes `accept_osm_but_update_pr`: the point of the OSM address `accepted_osm_id` is
 * the right one, and the point of the property registry unit is to correct. The name tells it apart from the
 * decisions accepting an OSM address without any correction of the property registry.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await renameAction(knex, 'accept_osm', 'accept_osm_but_update_pr');
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await renameAction(knex, 'accept_osm_but_update_pr', 'accept_osm');
};
