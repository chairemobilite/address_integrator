import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const finalView = `${streetsTable}_final`;

/**
 * Language of a combined street name: `fr` or `en`, the order of its parts when the name is rebuilt (French:
 * generic, then specific; English: specific, then generic). Set by the backend from the parsed name when the
 * street is saved, NULL until then, and editable in the validation. The final view gets the column.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(
        `ALTER TABLE ${streetsTable} ADD COLUMN language text CHECK (language IN ('fr', 'en'))`
    );
    await knex.raw(`
        CREATE OR REPLACE VIEW ${finalView} AS
        SELECT * FROM ${streetsTable}
        WHERE is_complete AND NOT is_ignored AND NOT is_errored
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${finalView}`);
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropColumn('language');
    });
    await knex.raw(`
        CREATE VIEW ${finalView} AS
        SELECT * FROM ${streetsTable}
        WHERE is_complete AND NOT is_ignored AND NOT is_errored
    `);
};
