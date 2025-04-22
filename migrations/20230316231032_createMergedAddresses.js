import { onUpdateTrigger } from '../src/knex/functions.js';

const tableName = 'merged_addresses';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex) {
    if (await knex.schema.hasTable(tableName)) {
        return;
    }
    await knex.schema.createTable(tableName, (table) => {
        table.uuid('id').unique().notNullable().defaultTo(knex.raw('gen_random_uuid()')).primary();
        table.uuid('street_id').index();
        table.foreign('street_id').references('merged_streets.id').onDelete('CASCADE');
        table.string('civic_number').index(); // does not include any suffix (letter) or unit (prefix)
        table.specificType('geography', 'geography(POINT)'); // can be overriden in the units table by a more precise location by unit/suffix
        table.specificType('land_role_geography', 'geography(POINT)');
        table.specificType('geobati_geography', 'geography(POINT)');
        table.specificType('google_geocoded_geography', 'geography(POINT)');
        table.index('geography', undefined, 'GIST');
        table.index('land_role_geography', undefined, 'GIST');
        table.boolean('is_in_land_role').index();
        table.boolean('is_in_geobati').index();
        table.boolean('is_in_postal').index();
        table.boolean('is_in_electors').index();
        table.boolean('is_valid').index();
        table.json('data');
        table.text('note');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });
    return knex.raw(onUpdateTrigger(tableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex) {
    return knex.schema.dropTable(tableName);
};
