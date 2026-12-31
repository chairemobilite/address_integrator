import { Knex } from 'knex';

if (!process.env.DB_RQA_TABLE_MOVED_POINTS) {
    throw new Error('DB_RQA_TABLE_MOVED_POINTS is not set');
}

const tableName = process.env.DB_RQA_TABLE_MOVED_POINTS;

/**
 * Points placed without property registry unit, for a new building that the property registry does not have yet:
 * `id_provinc` is null until its unit is placed with it, and `no_lot` outside any lot.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(tableName, (table) => {
        table.setNullable('id_provinc');
        table.setNullable('no_lot');
    });
};

/**
 * Fails, without changing anything, while there are points without unit or lot: they are not to be lost.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(tableName, (table) => {
        table.dropNullable('id_provinc');
        table.dropNullable('no_lot');
    });
};
