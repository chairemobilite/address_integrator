import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS_ERRORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_ERRORED is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS is not set');
}

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_ODONYMS_SCHEMA) {
    throw new Error('DB_QUEBEC_ODONYMS_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_ODONYMS_TABLE_OFFICIAL) {
    throw new Error('DB_QUEBEC_ODONYMS_TABLE_OFFICIAL is not set');
}

const combinedStreetsErroredNamesTableName = process.env.DB_COMBINED_TABLE_STREETS_ERRORED;
const dgeqOdonymsTableName = process.env.DB_DGEQ_SCHEMA + '.' + process.env.DB_DGEQ_TABLE_ODONYMS;
const boroughsTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA +
    '.' +
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS;
const municipalitiesTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA +
    '.' +
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(combinedStreetsErroredNamesTableName, (table) => {
        // Add a serial ID as the primary key
        table.increments('id').primary();

        // Main columns
        table.string('normalized').notNullable();
        table.integer('municipality_code').notNullable();
        table.string('borough_code').nullable();
        table.string('reason').nullable();

        // Street names as foreign keys from the respective views
        table.string('property_registry_name').nullable();
        table.string('openstreetmap_name').nullable();
        table.string('aq_route_name').nullable();
        table.string('stat_can_oda_name').nullable();
        table.string('quebec_odonym_name').nullable();
        // Other sources use IDs as foreign keys
        table.integer('dgeq_odonym_no_sequence').nullable();

        // Track which sources this street name appears in
        table.boolean('in_property_registry').notNullable().defaultTo(false);
        table.boolean('in_quebec_odonyms').notNullable().defaultTo(false);
        table.boolean('in_openstreetmap').notNullable().defaultTo(false);
        table.boolean('in_stat_can_oda').notNullable().defaultTo(false);
        table.boolean('in_dgeq').notNullable().defaultTo(false);
        table.boolean('in_adresses_quebec').notNullable().defaultTo(false);

        table
            .foreign('borough_code')
            .references('code')
            .inTable(boroughsTableName)
            .onDelete('CASCADE');
        table
            .foreign('municipality_code')
            .references('code_int')
            .inTable(municipalitiesTableName)
            .onDelete('CASCADE');
        table
            .foreign('dgeq_odonym_no_sequence')
            .references('no_sequence')
            .inTable(dgeqOdonymsTableName)
            .onDelete('CASCADE');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('municipality_code');
        table.index('borough_code');
        table.index('normalized');

        table.index('property_registry_name');
        table.index('openstreetmap_name');
        table.index('aq_route_name');
        table.index('stat_can_oda_name');
        table.index('dgeq_odonym_no_sequence');
        table.index('quebec_odonym_name');

        table.index('in_property_registry');
        table.index('in_quebec_odonyms');
        table.index('in_openstreetmap');
        table.index('in_stat_can_oda');
        table.index('in_dgeq');
        table.index('in_adresses_quebec');
    });

    return knex.raw(onUpdateTrigger(combinedStreetsErroredNamesTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(combinedStreetsErroredNamesTableName);
}
