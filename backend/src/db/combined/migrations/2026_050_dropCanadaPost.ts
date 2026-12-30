import { Knex } from 'knex';

import { up as createCacheTable } from './2025_009_createCanadaPostCacheTable.js';
import { up as addCacheMunicipalityAndProvince } from './2025_010_addMunicipalityProvinceToCanadaPostCache.js';

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

const addressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;

/**
 * The addresses are not validated with Canada Post: its terms do not allow to keep its data, nor to update other
 * data with it. Deletes the saved responses of its API for good, and the columns of the combined addresses for them.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable('canada_post_cache');
    await knex.schema.alterTable(addressesTable, (table) => {
        table.dropColumns('is_in_cp', 'canada_post_id', 'canada_post_full_address');
    });
};

/**
 * Creates the table and the columns again, without the deleted responses
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(addressesTable, (table) => {
        table.boolean('is_in_cp').notNullable().defaultTo(false).index();
        table.string('canada_post_id').nullable().index();
        table.string('canada_post_full_address').nullable();
    });
    await createCacheTable(knex);
    await addCacheMunicipalityAndProvince(knex);
};
