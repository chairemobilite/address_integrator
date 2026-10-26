import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * Traffic direction of the street, to draw arrows only on the one-way streets: 1 in the way direction,
 * -1 against it, 0 for two-way streets. Computed from the `oneway` tag, or implied by `junction=roundabout`
 * and the motorways. Null for the streets downloaded before this column.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.smallint('oneway');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropColumn('oneway');
    });
};
