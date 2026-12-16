import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * Whether the `official_name`, `official_name:left` and `official_name:right` tags of a street were refused
 * because they do not agree (e.g. `official_name` is not `left;right`, or a side tag is missing): the street
 * then has no official name, and the user is told why. False for the streets downloaded before this column.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.boolean('official_names_disagree').notNullable().defaultTo(false);
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropColumn('official_names_disagree');
    });
};
