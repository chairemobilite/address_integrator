import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/** What a decision has at least one of, besides its note */
const DECISION_CONDITION = `action IS NOT NULL OR report OR report_mamh OR moved_geog IS NOT NULL
    OR forced_osm_id IS NOT NULL OR accepted_osm_id IS NOT NULL`;

/**
 * `note`: free text on a source address, kept with the decision. An address can have a note alone, without any
 * decision.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN note text,
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION} OR note IS NOT NULL)
    `);
};

/**
 * The notes are lost.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE NOT (${DECISION_CONDITION})`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (${DECISION_CONDITION}),
            DROP COLUMN note
    `);
};
