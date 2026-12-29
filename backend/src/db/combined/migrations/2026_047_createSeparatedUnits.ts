import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_SEPARATED_UNITS) {
    throw new Error('DB_COMBINED_TABLE_SEPARATED_UNITS is not set');
}

const separatedUnitsTable = process.env.DB_COMBINED_TABLE_SEPARATED_UNITS;

/**
 * Property registry units separated by hand from their OSM door, from iD: their point does not follow it. The units
 * not listed are linked to the door of their lot with their civic number, or to the one at their point.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(separatedUnitsTable, (table) => {
        table.string('id_provinc').primary();
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(separatedUnitsTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(separatedUnitsTable);
};
