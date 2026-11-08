import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `report_mamh`: the error of a property registry address (street name, civic number or point, e.g. a civic number
 * out of the sequence of its street) is to report to the MAMH, which produces the property registry; only reported
 * errors are exported. Kept with the other action, like `report` for the RQA: a decision has an action or a report.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN report_mamh boolean NOT NULL DEFAULT false,
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report OR report_mamh)
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DELETE FROM ${decisionsTable} WHERE action IS NULL AND NOT report`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report),
            DROP COLUMN report_mamh
    `);
};
