import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

const addressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;

/**
 * Remove links to serial ids of source tables, which are regenerated at each import. Stable source
 * identifiers are kept: pr_id_provinc (with the address fields), osm_id and stat_can_oda_original_id.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(`${addressesTable}_pr_ids`);
    await knex.schema.dropTableIfExists(`${addressesTable}_osm_int_ids`);
    if (await knex.schema.hasColumn(addressesTable, 'stat_can_oda_id')) {
        await knex.schema.alterTable(addressesTable, (table) => {
            table.dropColumn('stat_can_oda_id');
        });
    }
};

/**
 * Recreate the empty structures: the dropped ids cannot be restored.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(addressesTable, (table) => {
        table.integer('stat_can_oda_id').nullable().index();
    });
    for (const [suffix, column] of [
        ['pr_ids', 'pr_address_id'],
        ['osm_int_ids', 'osm_internal_id'],
    ]) {
        await knex.schema.createTable(`${addressesTable}_${suffix}`, (table) => {
            table.increments('id').primary();
            table
                .integer('combined_address_id')
                .notNullable()
                .references('id')
                .inTable(addressesTable)
                .onDelete('CASCADE');
            table.integer(column).notNullable();
            table.unique(['combined_address_id', column]);
            table.index(column);
        });
    }
};
