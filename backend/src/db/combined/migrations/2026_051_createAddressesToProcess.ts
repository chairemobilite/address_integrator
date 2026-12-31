import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_ADDRESSES_TO_PROCESS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES_TO_PROCESS is not set');
}

const addressesToProcessTable = process.env.DB_COMBINED_TABLE_ADDRESSES_TO_PROCESS;

/**
 * Last list made of the addresses to process of each sector, which takes too long to make for iD to wait for it.
 *
 * - `sector_name`: former municipality or borough, or the municipality itself.
 * - `addresses`: the list as sent to iD (see `AddressToProcess`).
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(addressesToProcessTable, (table) => {
        table.integer('municipality_code').notNullable();
        table.string('sector_name').notNullable();
        table.primary(['municipality_code', 'sector_name']);
        table.jsonb('addresses').notNullable();
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(addressesToProcessTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(addressesToProcessTable);
};
