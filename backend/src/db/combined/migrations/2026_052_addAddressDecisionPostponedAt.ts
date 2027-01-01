import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `postponed_at`: when the address was postponed for the last time, to validate it again after a year (see
 * `decision_versions` in the backend). Unlike `updated_at`, a note or a report added since does not change it. The
 * addresses already postponed take their `updated_at`, the closest known date.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(decisionsTable, (table) => {
        table.timestamp('postponed_at');
    });
    // Without the trigger, which would change `updated_at`
    await knex.raw(`ALTER TABLE ${decisionsTable} DISABLE TRIGGER USER`);
    await knex.raw(
        `UPDATE ${decisionsTable} SET postponed_at = updated_at WHERE action = 'postpone'`
    );
    await knex.raw(`ALTER TABLE ${decisionsTable} ENABLE TRIGGER USER`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(decisionsTable, (table) => {
        table.dropColumn('postponed_at');
    });
};
