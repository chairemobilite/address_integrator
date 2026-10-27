import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const finalView = `${streetsTable}_final`;

/**
 * The combined streets table also keeps the work in progress of the validation (ignored, errored,
 * incomplete streets). A combined street is complete when it is in the required sources (RQRR, property
 * registry, OpenStreetMap) without difference between RQRR and OSM. `is_complete` is computed by the
 * backend after each validation, `completed_at` is when it became complete. The final view only has the
 * complete streets: the final objects, used to validate the addresses.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.boolean('is_complete').notNullable().defaultTo(false);
        table.timestamp('completed_at', { useTz: true });
        table.index('is_complete');
    });
    await knex.raw(`
        CREATE VIEW ${finalView} AS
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
        table.dropIndex('is_complete');
        table.dropColumn('is_complete');
        table.dropColumn('completed_at');
    });
};
