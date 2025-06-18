import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_STREETS_OSM_STREETS_JOIN_TABLE) {
    throw new Error('DB_COMBINED_STREETS_OSM_STREETS_JOIN_TABLE is not set');
}

if (!process.env.DB_COMBINED_STREETS_PROPERTY_REGISTRY_JOIN_TABLE) {
    throw new Error('DB_COMBINED_STREETS_PROPERTY_REGISTRY_JOIN_TABLE is not set');
}

if (!process.env.DB_COMBINED_STREETS_ALT_NAMES_JOIN_TABLE) {
    throw new Error('DB_COMBINED_STREETS_ALT_NAMES_JOIN_TABLE is not set');
}

if (!process.env.DB_COMBINED_STREETS_LOCALIZED_NAMES_JOIN_TABLE) {
    throw new Error('DB_COMBINED_STREETS_LOCALIZED_NAMES_JOIN_TABLE is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;
const combinedStreetsTableNameWithSchema =
    process.env.DB_COMBINED_SCHEMA + '.' + combinedStreetsTableName;
const osmStreetsJoinTableName = process.env.DB_COMBINED_STREETS_OSM_STREETS_JOIN_TABLE;
const propertyRegistryJoinTableName = process.env.DB_COMBINED_STREETS_PROPERTY_REGISTRY_JOIN_TABLE;
const altNamesJoinTableName = process.env.DB_COMBINED_STREETS_ALT_NAMES_JOIN_TABLE;
const localizedNamesJoinTableName = process.env.DB_COMBINED_STREETS_LOCALIZED_NAMES_JOIN_TABLE;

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

// Referenced table names
const dgeqOdonymsTableName = process.env.DB_DGEQ_SCHEMA + '.' + process.env.DB_DGEQ_TABLE_ODONYMS;
const quebecOdonymsTableName =
    process.env.DB_QUEBEC_ODONYMS_SCHEMA + '.' + process.env.DB_QUEBEC_ODONYMS_TABLE_OFFICIAL;
const aqRoutesTableName =
    process.env.DB_ADRESSES_QUEBEC_SCHEMA + '.' + process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const osmStreetsTableName =
    process.env.DB_OPENSTREETMAP_SCHEMA + '.' + process.env.DB_OPENSTREETMAP_TABLE_STREETS;
const propertyRegistryTableName =
    process.env.DB_PROPERTY_REGISTRY_SCHEMA + '.' + process.env.DB_PROPERTY_REGISTRY_TABLE;

export const up = async function (knex: Knex): Promise<void> {
    // Create main combined_streets table
    await knex.schema.createTable(combinedStreetsTableName, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // UUID with auto-generation
        table.uuid('uuid').unique().notNullable().defaultTo(knex.raw('gen_random_uuid()'));

        // Basic street information
        table.integer('municipality_code');
        table.string('full_name');
        table.string('homogenized_name');
        table.string('specific');
        table.string('generic');
        table.string('link');
        table.integer('number');
        table.string('direction');
        table.boolean('generic_before');
        table.string('postal_full_name');
        table.string('sign_name');
        table.string('old_municipality_name');
        table.integer('dgeq_odonym_no_sequence');
        table.integer('quebec_odonym_id');
        table.string('aq_routes_idrte');

        // Foreign key references
        table
            .foreign('dgeq_odonym_no_sequence')
            .references('no_sequence')
            .inTable(dgeqOdonymsTableName)
            .onDelete('CASCADE');
        table
            .foreign('quebec_odonym_id')
            .references('id')
            .inTable(quebecOdonymsTableName)
            .onDelete('CASCADE');
        table
            .foreign('aq_routes_idrte')
            .references('idrte')
            .inTable(aqRoutesTableName)
            .onDelete('CASCADE');

        // Note field
        table.string('note');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('uuid');
        table.index('municipality_code');
        table.index('full_name');
        table.index('homogenized_name');
        table.index('specific');
        table.index('generic');
        table.index('dgeq_odonym_no_sequence');
        table.index('quebec_odonym_id');
        table.index('aq_routes_idrte');
    });

    // Create OSM streets join table
    await knex.schema.createTable(osmStreetsJoinTableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.integer('combined_street_id').notNullable();
        table.integer('osm_streets_id').notNullable();

        // Foreign key constraints
        table
            .foreign('combined_street_id')
            .references('id')
            .inTable(combinedStreetsTableNameWithSchema)
            .onDelete('CASCADE');
        table
            .foreign('osm_streets_id')
            .references('id')
            .inTable(osmStreetsTableName)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicate relationships
        table.unique(['combined_street_id', 'osm_streets_id']);

        // Indexes
        table.index('combined_street_id');
        table.index('osm_streets_id');
    });

    // Create property registry join table
    await knex.schema.createTable(propertyRegistryJoinTableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.integer('combined_street_id').notNullable();
        table.string('property_registry_id_provinc').notNullable();

        // Foreign key constraints
        table
            .foreign('combined_street_id')
            .references('id')
            .inTable(combinedStreetsTableNameWithSchema)
            .onDelete('CASCADE');
        table
            .foreign('property_registry_id_provinc')
            .references('id_provinc')
            .inTable(propertyRegistryTableName)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicate relationships
        table.unique(['combined_street_id', 'property_registry_id_provinc']);

        // Indexes
        table.index('combined_street_id');
        table.index('property_registry_id_provinc');
    });

    // Create alternate names join table
    await knex.schema.createTable(altNamesJoinTableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.integer('combined_street_id').notNullable();
        table.string('alt_name').notNullable();

        // Foreign key constraint
        table
            .foreign('combined_street_id')
            .references('id')
            .inTable(combinedStreetsTableNameWithSchema)
            .onDelete('CASCADE');

        // Indexes
        table.index('combined_street_id');
        table.index('alt_name');
    });

    // Create localized names join table
    await knex.schema.createTable(localizedNamesJoinTableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.integer('combined_street_id').notNullable();
        table.string('localized_name').notNullable();
        table.string('language').notNullable();

        // Foreign key constraint
        table
            .foreign('combined_street_id')
            .references('id')
            .inTable(combinedStreetsTableNameWithSchema)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicate localized names for the same language
        table.unique(['combined_street_id', 'language', 'localized_name']);

        // Indexes
        table.index('combined_street_id');
        table.index('localized_name');
        table.index('language');
    });

    // Add update triggers to all tables
    await knex.raw(onUpdateTrigger(combinedStreetsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order to handle foreign key constraints
    await knex.schema.dropTable(localizedNamesJoinTableName);
    await knex.schema.dropTable(altNamesJoinTableName);
    await knex.schema.dropTable(propertyRegistryJoinTableName);
    await knex.schema.dropTable(osmStreetsJoinTableName);
    await knex.schema.dropTable(combinedStreetsTableName);
};
