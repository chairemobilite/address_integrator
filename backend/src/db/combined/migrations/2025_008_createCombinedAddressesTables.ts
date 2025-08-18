import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

// Data source schemas and tables
if (!process.env.DB_PROPERTY_REGISTRY_SCHEMA) {
    throw new Error('DB_PROPERTY_REGISTRY_SCHEMA is not set');
}

if (!process.env.DB_PROPERTY_REGISTRY_TABLE) {
    throw new Error('DB_PROPERTY_REGISTRY_TABLE is not set');
}

if (!process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES) {
    throw new Error('DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

if (!process.env.DB_DGEQ_TABLE_ADDRESSES) {
    throw new Error('DB_DGEQ_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_SCHEMA) {
    throw new Error('DB_ADRESSES_QUEBEC_SCHEMA is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_UNITS is not set');
}

if (!process.env.DB_OPENSTREETMAP_SCHEMA) {
    throw new Error('DB_OPENSTREETMAP_SCHEMA is not set');
}

if (!process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES) {
    throw new Error('DB_OPENSTREETMAP_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_STAT_CAN_ODA_SCHEMA) {
    throw new Error('DB_STAT_CAN_ODA_SCHEMA is not set');
}

if (!process.env.DB_STAT_CAN_ODA_TABLE) {
    throw new Error('DB_STAT_CAN_ODA_TABLE is not set');
}

const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const combinedAddressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;

// Referenced tables for foreign keys
const prSchema = process.env.DB_PROPERTY_REGISTRY_SCHEMA;
const prTable = process.env.DB_PROPERTY_REGISTRY_TABLE;
const prAddressesTable = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
const dgeqSchema = process.env.DB_DGEQ_SCHEMA;
const dgeqAddressesTable = process.env.DB_DGEQ_TABLE_ADDRESSES;
const aqSchema = process.env.DB_ADRESSES_QUEBEC_SCHEMA;
const aqAddressesTable = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES;
const aqUnitsTable = process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS;
const osmSchema = process.env.DB_OPENSTREETMAP_SCHEMA;
const osmAddressesTable = process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES;
const odaSchema = process.env.DB_STAT_CAN_ODA_SCHEMA;
const odaTable = process.env.DB_STAT_CAN_ODA_TABLE;

// Join tablenames
const prIdsJoinTable = `${combinedAddressesTable}_pr_ids`;
const prIdProvincsJoinTable = `${combinedAddressesTable}_pr_id_provincs`;
const aqIdadrJoinTable = `${combinedAddressesTable}_aq_idadr`;
const osmIntIdsJoinTable = `${combinedAddressesTable}_osm_int_ids`;
const osmIdsJoinTable = `${combinedAddressesTable}_osm_ids`;

export const up = async function (knex: Knex): Promise<void> {
    // Create main combined_addresses table
    await knex.schema.createTable(combinedAddressesTable, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // UUID with auto-generation
        table.uuid('uuid').unique().notNullable().defaultTo(knex.raw('gen_random_uuid()'));

        // Foreign key to combined streets
        table
            .integer('combined_street_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedStreetsTable}`)
            .onDelete('CASCADE');

        // Address components
        table.integer('unit_number').nullable();
        table.integer('civic_number').notNullable();
        table.string('civic_number_suffix').nullable();
        table.integer('municipality_code').notNullable();
        table.string('postal_code').nullable();
        table.string('postal_municipality_name').nullable();

        // Data source presence flags
        table.boolean('is_in_pr').notNullable().defaultTo(false);
        table.boolean('is_in_dgeq').notNullable().defaultTo(false);
        table.boolean('is_in_osm').notNullable().defaultTo(false);
        table.boolean('is_in_aq').notNullable().defaultTo(false);
        table.boolean('is_in_oda').notNullable().defaultTo(false);
        table.boolean('is_in_cp').notNullable().defaultTo(false);

        // Single foreign key references (1:1 relationships)
        table
            .string('aq_idunite')
            .nullable()
            .references('idunite')
            .inTable(`${aqSchema}.${aqUnitsTable}`)
            .onDelete('SET NULL');
        table
            .integer('dgeq_no_sequence')
            .nullable()
            .references('no_sequence')
            .inTable(`${dgeqSchema}.${dgeqAddressesTable}`)
            .onDelete('SET NULL');
        table
            .integer('stat_can_oda_id')
            .nullable()
            .references('id')
            .inTable(`${odaSchema}.${odaTable}`)
            .onDelete('SET NULL');
        table
            .string('stat_can_oda_original_id')
            .nullable()
            .references('original_id')
            .inTable(`${odaSchema}.${odaTable}`)
            .onDelete('SET NULL');

        // Canada Post data (no FK as we don't have a Canada Post table yet)à
        table.string('canada_post_id').nullable(); // we may have to pay to get detail address data including id
        table.string('canada_post_full_address').nullable();

        // Geographic data
        table.specificType('geog', 'geography(Point, 4326)').nullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes for data source flags
        table.index('is_in_pr');
        table.index('is_in_dgeq');
        table.index('is_in_osm');
        table.index('is_in_aq');
        table.index('is_in_oda');
        table.index('is_in_cp');

        // Indexes for foreign keys and common query columns
        table.index('uuid');
        table.index('combined_street_id');
        table.index('municipality_code');
        table.index('civic_number');
        table.index('postal_code');
        table.index('postal_municipality_name');
        table.index('aq_idunite');
        table.index('dgeq_no_sequence');
        table.index('stat_can_oda_id');
        table.index('stat_can_oda_original_id');
        table.index('canada_post_id');

        // Geographic index
        table.index('geog', undefined, 'GIST');
    });

    // Create join table for Property Registry address IDs (many addresses can link to many PR address records)
    await knex.schema.createTable(prIdsJoinTable, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_address_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedAddressesTable}`)
            .onDelete('CASCADE');
        table
            .integer('pr_address_id')
            .notNullable()
            .references('id')
            .inTable(`${prSchema}.${prAddressesTable}`)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicates
        table.unique(['combined_address_id', 'pr_address_id']);

        // Indexes
        table.index('combined_address_id');
        table.index('pr_address_id');
    });

    // Create join table for Property Registry id_provinc (main PR table)
    await knex.schema.createTable(prIdProvincsJoinTable, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_address_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedAddressesTable}`)
            .onDelete('CASCADE');
        table
            .string('pr_id_provinc', 23)
            .notNullable()
            .references('id_provinc')
            .inTable(`${prSchema}.${prTable}`)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicates
        table.unique(['combined_address_id', 'pr_id_provinc']);

        // Indexes
        table.index('combined_address_id');
        table.index('pr_id_provinc');
    });

    // Create join table for Adresses Quebec idadr (multiple units can share same address)
    await knex.schema.createTable(aqIdadrJoinTable, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_address_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedAddressesTable}`)
            .onDelete('CASCADE');
        table
            .string('aq_idadr', 32)
            .notNullable()
            .references('idadr')
            .inTable(`${aqSchema}.${aqAddressesTable}`)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicates
        table.unique(['combined_address_id', 'aq_idadr']);

        // Indexes
        table.index('combined_address_id');
        table.index('aq_idadr');
    });

    // Create join table for OpenStreetMap internal IDs
    await knex.schema.createTable(osmIntIdsJoinTable, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_address_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedAddressesTable}`)
            .onDelete('CASCADE');
        table
            .integer('osm_internal_id')
            .notNullable()
            .references('id')
            .inTable(`${osmSchema}.${osmAddressesTable}`)
            .onDelete('CASCADE');

        // Unique constraint to prevent duplicates
        table.unique(['combined_address_id', 'osm_internal_id']);

        // Indexes
        table.index('combined_address_id');
        table.index('osm_internal_id');
    });

    // Create join table for OpenStreetMap original IDs (node/way/relation format)
    await knex.schema.createTable(osmIdsJoinTable, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_address_id')
            .notNullable()
            .references('id')
            .inTable(`${combinedSchema}.${combinedAddressesTable}`)
            .onDelete('CASCADE');
        table.string('osm_id').notNullable(); // e.g., 'node/1234567890'

        // Unique constraint to prevent duplicates
        table.unique(['combined_address_id', 'osm_id']);

        // Indexes
        table.index('combined_address_id');
        table.index('osm_id');
    });

    // Add update trigger to main table only (join tables don't have timestamps)
    await knex.raw(onUpdateTrigger(combinedAddressesTable));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop join tables in reverse order to handle foreign key constraints
    await knex.schema.dropTableIfExists(osmIdsJoinTable);
    await knex.schema.dropTableIfExists(osmIntIdsJoinTable);
    await knex.schema.dropTableIfExists(aqIdadrJoinTable);
    await knex.schema.dropTableIfExists(prIdProvincsJoinTable);
    await knex.schema.dropTableIfExists(prIdsJoinTable);

    // Drop main table
    await knex.schema.dropTableIfExists(combinedAddressesTable);
};
