import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * Name keys of https://wiki.openstreetmap.org/wiki/Names missing from the streets table (`full_name`,
 * `bridge:name`, `tunnel:name`), and the route number `ref`, from which the numbered route names
 * (e.g. `Route 344`) are compared with RQRR. Null for the streets downloaded before these columns.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.string('full_name');
        table.string('bridge_name');
        table.string('tunnel_name');
        table.string('ref');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropColumn('full_name');
        table.dropColumn('bridge_name');
        table.dropColumn('tunnel_name');
        table.dropColumn('ref');
    });
};
