import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `report_reason` and `report_mamh_reason`: optional reason of the report of an address to the RQA (`report`) and
 * to the MAMH (`report_mamh`), each one written for its recipient and exported with its reports; `reason` stays the
 * one of the action of the decision. The reason of the decisions reported so far, which was the one of their
 * reports too, is copied to the reason of each of their reports.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN report_reason text,
            ADD COLUMN report_mamh_reason text
    `);
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET report_reason = CASE WHEN report THEN reason END,
            report_mamh_reason = CASE WHEN report_mamh THEN reason END
        WHERE reason IS NOT NULL AND (report OR report_mamh)
    `);
};

/**
 * The reason of a report goes back to the reason of a decision without one.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET reason = COALESCE(report_reason, report_mamh_reason)
        WHERE reason IS NULL
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP COLUMN report_reason,
            DROP COLUMN report_mamh_reason
    `);
};
