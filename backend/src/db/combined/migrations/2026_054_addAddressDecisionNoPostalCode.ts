import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** What a decision has at least one of, besides `no_postal_code` */
const DECISION_CONDITION = `action IS NOT NULL OR report OR report_mamh OR moved_geog IS NOT NULL
    OR forced_osm_id IS NOT NULL OR accepted_osm_id IS NOT NULL OR note IS NOT NULL`;

/**
 * `no_postal_code`: a RQA address which has no postal code of Canada Post, e.g. a station, whatever the RQA has: its
 * `addr:postcode` is not expected in OSM. Kept with the decision, with its own optional reason.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN no_postal_code boolean NOT NULL DEFAULT false,
            ADD COLUMN no_postal_code_reason text,
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION} OR no_postal_code)
    `);
};

/**
 * The addresses without postal code are lost.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE NOT (${DECISION_CONDITION})`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION}),
            DROP COLUMN no_postal_code,
            DROP COLUMN no_postal_code_reason
    `);
};
