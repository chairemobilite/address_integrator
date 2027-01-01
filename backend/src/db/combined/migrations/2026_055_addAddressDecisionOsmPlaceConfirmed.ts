import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** What a decision has at least one of, besides `osm_place_confirmed` */
const DECISION_CONDITION = `action IS NOT NULL OR report OR report_mamh OR moved_geog IS NOT NULL
    OR forced_osm_id IS NOT NULL OR accepted_osm_id IS NOT NULL OR note IS NOT NULL OR no_postal_code`;

/**
 * `osm_place_confirmed`: the OSM address of a source address is at the right place, even far from the point of its unit,
 * which is the same for all the addresses of the unit. Kept with the decision, with its own optional reason.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN osm_place_confirmed boolean NOT NULL DEFAULT false,
            ADD COLUMN osm_place_confirmed_reason text,
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION} OR osm_place_confirmed)
    `);
};

/**
 * The confirmed places are lost.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE NOT (${DECISION_CONDITION})`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION}),
            DROP COLUMN osm_place_confirmed,
            DROP COLUMN osm_place_confirmed_reason
    `);
};
