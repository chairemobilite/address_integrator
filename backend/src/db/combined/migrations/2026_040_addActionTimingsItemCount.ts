import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ACTION_TIMINGS) {
    throw new Error('DB_COMBINED_TABLE_ACTION_TIMINGS is not set');
}

const timingsTable = process.env.DB_COMBINED_TABLE_ACTION_TIMINGS;

/**
 * Number of items (e.g. streets corrected) done in one timed action, the duration of an item being the sum of the
 * durations of an action type divided by the sum of its counts. 1 for the timings saved before.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(timingsTable, (table) => {
        table.integer('item_count').notNullable().defaultTo(1).checkPositive();
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(timingsTable, (table) => {
        table.dropColumn('item_count');
    });
};
