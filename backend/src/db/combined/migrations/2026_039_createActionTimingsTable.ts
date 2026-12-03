import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_ACTION_TIMINGS) {
    throw new Error('DB_COMBINED_TABLE_ACTION_TIMINGS is not set');
}

const timingsTable = process.env.DB_COMBINED_TABLE_ACTION_TIMINGS;

/**
 * Durations of the actions timed by hand in the validation UI (e.g. correcting a street name in OSM), for their
 * mean and median durations by type of action. `action` is the type of action chosen in the UI, which can get new
 * types without migration.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(timingsTable, (table) => {
        table.increments('id').primary();
        table.string('action').notNullable();
        table.integer('duration_seconds').notNullable();
        table.check('duration_seconds >= 0');
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(timingsTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(timingsTable);
};
