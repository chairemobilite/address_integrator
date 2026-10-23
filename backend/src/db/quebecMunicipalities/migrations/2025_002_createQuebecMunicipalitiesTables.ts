import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS is not set');
}

// Table names from environment variables with defaults
const municipalitiesTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;
const mrcsTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS;
const boroughsTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS;

export const up = async function (knex: Knex): Promise<void> {
    // Create Quebec MRCs table
    await knex.schema.createTable(mrcsTableName, (table) => {
        table.increments('id').primary();
        table.string('code').notNullable().unique();
        table.string('name').notNullable();
        table.string('region');

        // Geographic data
        table.specificType('geog', 'geography(MultiPolygon, 4326)');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('geog', undefined, 'GIST');
        table.index('code');
        table.index('name');
        table.index('region');
    });

    // Create Quebec municipalities table
    await knex.schema.createTable(municipalitiesTableName, (table) => {
        table.increments('id').primary();
        table.string('code').notNullable().unique();
        table.integer('code_int').nullable().unique();
        table.string('name').notNullable();
        table.string('administrative_region');
        table.integer('mrc_id').references('id').inTable(mrcsTableName);
        table.string('metropolitan_community');

        // Geographic data
        table.specificType('geog', 'geography(MultiPolygon, 4326)');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('geog', undefined, 'GIST');
        table.index('code');
        table.index('code_int');
        table.index('name');
        table.index('mrc_id');
        table.index('administrative_region');
    });

    // Create Quebec boroughs table
    await knex.schema.createTable(boroughsTableName, (table) => {
        table.increments('id').primary();
        table.string('code').notNullable().unique();
        table.string('name').notNullable();
        table.string('municipality_name');
        table.string('municipality_code');
        table.integer('municipality_id').references('id').inTable(municipalitiesTableName);

        // Geographic data
        table.specificType('geog', 'geography(MultiPolygon, 4326)');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('geog', undefined, 'GIST');
        table.index('code');
        table.index('name');
        table.index('municipality_code');
        table.index('municipality_name');
        table.index('municipality_id');
    });

    // Add update triggers to all tables
    await knex.raw(onUpdateTrigger(mrcsTableName));
    await knex.raw(onUpdateTrigger(municipalitiesTableName));
    await knex.raw(onUpdateTrigger(boroughsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order
    await knex.schema.dropTableIfExists(boroughsTableName);
    await knex.schema.dropTableIfExists(municipalitiesTableName);
    await knex.schema.dropTableIfExists(mrcsTableName);
};
