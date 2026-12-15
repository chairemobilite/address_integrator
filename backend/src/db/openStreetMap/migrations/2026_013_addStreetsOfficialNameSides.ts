import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * `official_name:left` and `official_name:right` of a street whose sides have the same name with another
 * discriminator in the RQRR (e.g. `Boulevard des Laurentides (Chomedey)` and `Boulevard des Laurentides
 * (Vimont)` in Laval), as `name:left` and `name:right` for the names. Null for the streets downloaded before
 * these columns.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.string('official_name_left');
        table.string('official_name_right');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropColumn('official_name_left');
        table.dropColumn('official_name_right');
    });
};
