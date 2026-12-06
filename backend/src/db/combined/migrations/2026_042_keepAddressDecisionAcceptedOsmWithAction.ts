import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** Actions of the decisions table other than the one accepting the point of an OSM address */
const OTHER_ACTIONS = `'postpone', 'unit', 'suffix', 'keep', 'accept_rqa', 'accept_rqa_street',
                 'accept_without_pr', 'accept_out_of_sequence'`;

/**
 * The point of an OSM address accepted for a property registry address (`accepted_osm_id`, the point of the unit
 * being to correct) is no longer an action: it is kept with the action of the decision, e.g. the one accepting the
 * address out of the sequence of its street or with its RQA address, which the address needs to stay combined. A
 * decision can have it alone. Its optional reason is in `accepted_osm_reason`, apart from the one of the action.
 * The `accept_osm_but_update_pr` decisions lose their action and their reason is moved to it.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN accepted_osm_reason text,
            DROP CONSTRAINT ${decisionsTable}_action_check,
            DROP CONSTRAINT ${decisionsTable}_accepted_osm_id_check,
            DROP CONSTRAINT ${decisionsTable}_check
    `);
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET action = NULL, accepted_osm_reason = reason, reason = NULL
        WHERE action = 'accept_osm_but_update_pr'
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN (${OTHER_ACTIONS})),
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report OR report_mamh
                OR moved_geog IS NOT NULL OR forced_osm_id IS NOT NULL OR accepted_osm_id IS NOT NULL)
    `);
};

/**
 * The accepted point of an OSM address is an action again: the one of the decisions without action, with its
 * reason. A decision with another action keeps this action, and no longer has an accepted OSM address.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            DROP CONSTRAINT ${decisionsTable}_check
    `);
    await knex.raw(`
        UPDATE ${decisionsTable} SET accepted_osm_id = NULL
        WHERE action IS NOT NULL AND accepted_osm_id IS NOT NULL
    `);
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET action = 'accept_osm_but_update_pr', reason = accepted_osm_reason
        WHERE accepted_osm_id IS NOT NULL
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD CONSTRAINT ${decisionsTable}_action_check
                CHECK (action IN ('accept_osm_but_update_pr', ${OTHER_ACTIONS})),
            ADD CONSTRAINT ${decisionsTable}_accepted_osm_id_check
                CHECK ((action IS NOT DISTINCT FROM 'accept_osm_but_update_pr') = (accepted_osm_id IS NOT NULL)),
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report OR report_mamh
                OR moved_geog IS NOT NULL OR forced_osm_id IS NOT NULL),
            DROP COLUMN accepted_osm_reason
    `);
};
