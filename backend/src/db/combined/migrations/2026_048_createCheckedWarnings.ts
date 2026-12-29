import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_CHECKED_WARNINGS) {
    throw new Error('DB_COMBINED_TABLE_CHECKED_WARNINGS is not set');
}

const checkedWarningsTable = process.env.DB_COMBINED_TABLE_CHECKED_WARNINGS;

/**
 * Warnings of iD on the source addresses checked by hand and kept as they are: they no longer keep their sector from
 * being complete.
 *
 * - `kind`: kind of warning, e.g. `other_lot`. The API can get new ones without migration.
 * - `source` and `source_id`: `rqa` and its `identifiant_unique_adresse`, or `osm` and its `osm_id`.
 * - `source_version`: version of the address when it was checked. The warning is back once the address changes.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(checkedWarningsTable, (table) => {
        table.string('kind').notNullable();
        table.string('source').notNullable();
        table.string('source_id').notNullable();
        table.primary(['kind', 'source', 'source_id']);
        table.string('source_version').notNullable();
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(checkedWarningsTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(checkedWarningsTable);
};
