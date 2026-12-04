import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}
if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS is not set');
}

const municipalitiesTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;
const tableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_DISTRICTS;

/**
 * Districts of a municipality that are not administrative territories, ex: the former municipalities of Laval,
 * often used as street discriminators. Filled by importDistricts.sh from a source of the municipality, kept
 * apart from the tables recreated by the boundaries import.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.increments('id').primary();
        table
            .integer('municipality_code')
            .notNullable()
            .references('code_int')
            .inTable(municipalitiesTableName)
            .onUpdate('CASCADE')
            .onDelete('CASCADE');
        // Type of district, ex: former_municipality
        table.string('kind').notNullable();
        table.string('name').notNullable();
        // URL or file of the imported data
        table.string('source').notNullable();
        table.specificType('geog', 'geography(MultiPolygon, 4326)').notNullable();
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
        table.unique(['municipality_code', 'kind', 'name']);
        table.index('geog', undefined, 'GIST');
    });
    await knex.raw(onUpdateTrigger(tableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(tableName);
};
