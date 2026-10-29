import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES) {
    throw new Error('DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES is not set');
}

const summariesTable = process.env.DB_COMBINED_TABLE_STREET_VALIDATION_SUMMARIES;

/**
 * Summary of the last street validation of each municipality (lists of the streets to check, differing
 * between RQRR and OSM and in too few sources), as returned to the UI, so that it is shown when the UI
 * opens without running the validation again, which is long for large municipalities. The backend saves it
 * at each validation and action, and deletes it with the combined streets of the municipality.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(summariesTable, (table) => {
        table.integer('municipality_code').primary();
        table.jsonb('summary').notNullable();
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(summariesTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(summariesTable);
};
