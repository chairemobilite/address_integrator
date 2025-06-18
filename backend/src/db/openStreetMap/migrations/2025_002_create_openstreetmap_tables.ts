import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

if (!process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES) {
    throw new Error('DB_OPENSTREETMAP_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;
const addressesTableName = process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES;
const localizedTagsTableName = process.env.DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS;

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create streets table
    await knex.schema.createTable(streetsTableName, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // IDs
        table.string('osm_id').unique().notNullable(); // e.g., 'node/1234567890', 'way/1234567890', 'relation/1234567890'
        table.string('element_type').notNullable(); // e.g., 'node', 'way', 'relation'
        table.bigInteger('element_id').notNullable();

        // Highway tag
        table.string('highway');

        // Names
        table.string('name');
        table.string('name_left');
        table.string('name_right');
        table.string('int_name');
        table.string('loc_name');
        table.string('nat_name');
        table.string('official_name');
        table.string('old_name');
        table.string('ref_name');
        table.string('reg_name');
        table.string('short_name');
        table.string('sorting_name');
        table.string('alt_name');
        table.string('nickname');
        table.string('proposed_name');

        // Geographic data
        table.specificType('geog', 'geography(LineString, 4326)');

        // Indexes
        table.index('geog', undefined, 'GIST');
        table.index('name');
        table.index('highway');
        table.index('osm_id');
        table.index('element_id');
        table.index('element_type');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });

    // Create localized tags table
    await knex.schema.createTable(localizedTagsTableName, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // Foreign key to streets table
        table
            .integer('street_id')
            .notNullable()
            .references('id')
            .inTable(streetsTableName)
            .onDelete('CASCADE');

        // Name information
        table.string('language').notNullable();
        table.string('tag').notNullable();
        table.string('value').notNullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Unique constraint to prevent duplicate names of the same type for the same street
        table.unique(['street_id', 'language', 'tag']);
    });

    // Create addresses table
    await knex.schema.createTable(addressesTableName, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();
        table.string('osm_id').notNullable();
        table.string('element_type').notNullable();
        table.bigInteger('element_id').notNullable();

        // Address components
        table.string('entrance');
        table.string('routing_entrance');
        table.string('housenumber');
        table.string('unit');
        table.string('flats');
        table.string('street');
        table.string('city');
        table.string('borough');
        table.string('province');
        table.string('country');
        table.string('postcode');
        table.string('state');
        table.string('suburb');
        table.string('district');
        table.string('full');
        table.string('floor');
        table.string('door');
        table.string('block');
        table.string('place');
        table.string('hamlet');
        table.string('neighbourhood');
        table.string('quarter');
        table.string('subdistrict');
        table.string('plot');
        table.string('block_number');

        // Geographic data
        table.specificType('geog', 'geography(Point, 4326)');

        // Indexes
        table.index('geog', undefined, 'GIST');
        table.index('osm_id');
        table.index('element_id');
        table.index('element_type');
        table.index('street');
        table.index('city');
        table.index('postcode');
        table.index('entrance');
        table.index('routing_entrance');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });

    // Add update triggers
    await knex.raw(onUpdateTrigger(streetsTableName));
    await knex.raw(onUpdateTrigger(localizedTagsTableName));
    await knex.raw(onUpdateTrigger(addressesTableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(addressesTableName);
    await knex.schema.dropTable(localizedTagsTableName);
    await knex.schema.dropTable(streetsTableName);
};
