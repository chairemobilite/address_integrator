import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_ODONYMS_SCHEMA) {
    throw new Error('DB_QUEBEC_ODONYMS_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_ODONYMS_TABLE_OFFICIAL) {
    throw new Error('DB_QUEBEC_ODONYMS_TABLE_OFFICIAL is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_SCHEMA) {
    throw new Error('DB_ADRESSES_QUEBEC_SCHEMA is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (!process.env.DB_DGEQ_TABLE_ODONYMS) {
    throw new Error('DB_DGEQ_TABLE_ODONYMS is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

// Referenced table names
const dgeqOdonymsTableName = process.env.DB_DGEQ_SCHEMA + '.' + process.env.DB_DGEQ_TABLE_ODONYMS;
const quebecOdonymsTableName =
    process.env.DB_QUEBEC_ODONYMS_SCHEMA + '.' + process.env.DB_QUEBEC_ODONYMS_TABLE_OFFICIAL;
const boroughsTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA +
    '.' +
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS;
const municipalitiesTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA +
    '.' +
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;

export const up = async function (knex: Knex): Promise<void> {
    // Create main combined_streets table
    await knex.schema.createTable(combinedStreetsTableName, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // UUID with auto-generation
        table.uuid('uuid').unique().notNullable().defaultTo(knex.raw('gen_random_uuid()'));

        // Basic street information
        table.integer('municipality_code').notNullable();
        table.string('borough_code');

        // Original street information
        table.string('corrected_street_name').notNullable(); // e.g. "Rue des Étoiles Ouest"
        table.string('normalized_street_name').notNullable(); // e.g. "rue des etoiles ouest"

        table.string('generic').nullable(); // e.g. "Rue"
        table.string('generic_normalized').nullable(); // e.g. "rue"
        table.string('specific').nullable(); // e.g. "Étoiles" (Core)
        table.string('specific_normalized').nullable(); // e.g. "etoiles"
        table.string('determinant').nullable(); // e.g. "des"
        table.string('determinant_normalized').nullable(); // e.g. "des"
        table.string('orientation').nullable(); // e.g. "Ouest"
        table.string('orientation_normalized').nullable(); // e.g. "ouest"

        table.string('postal_full_name').nullable();
        table.string('sign_name').nullable();
        table.string('postal_municipality_name').nullable();

        table.specificType('alt_names', 'character varying[]').nullable();

        // example: 100e Avenue => true, Rue des Fleurs => false
        table.boolean('is_number').notNullable().defaultTo(false);
        table.integer('number').nullable(); // e.g. 100 in "100e Avenue"
        table.string('number_suffix').nullable(); // e.g. "e" in "100e Avenue"

        // Street names as foreign keys from the respective views
        table.string('property_registry_street_name').nullable();
        table.string('openstreetmap_street_name').nullable();
        table.string('aq_route_street_name').nullable();
        table.string('stat_can_oda_street_name').nullable();

        // Other sources use IDs as foreign keys
        table.string('quebec_odonym_name').nullable();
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

        // Note field
        table.string('note');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('uuid');
        table.index('municipality_code');
        table.index('borough_code');
        table.index('normalized_street_name');

        table.index('property_registry_street_name');
        table.index('openstreetmap_street_name');
        table.index('aq_route_street_name');
        table.index('stat_can_oda_street_name');
        table.index('dgeq_odonym_no_sequence');
        table.index('quebec_odonym_name');

        table.index('in_property_registry');
        table.index('in_quebec_odonyms');
        table.index('in_openstreetmap');
        table.index('in_stat_can_oda');
        table.index('in_dgeq');
        table.index('in_adresses_quebec');
    });

    // Add update triggers to all tables
    await knex.raw(onUpdateTrigger(combinedStreetsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order to handle foreign key constraints
    await knex.schema.dropTable(combinedStreetsTableName);
};
