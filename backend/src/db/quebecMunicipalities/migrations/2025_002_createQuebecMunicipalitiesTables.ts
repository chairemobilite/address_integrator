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
        table.text('physical_address_line1');
        table.text('physical_address_line2');
        table.text('postal_address_line1');
        table.text('postal_address_line2');
        table.string('postal_code');
        table.string('phone');
        table.string('fax');
        table.string('email');
        table.string('website');
        table.date('constitution_date');
        table.integer('population');
        table.string('region');
        table.string('designation_code');
        table.string('designation_description');
        table.decimal('total_area', 10, 3);
        table.decimal('terrestrial_area', 10, 3);
        table.string('president');
        table.string('prefect');
        table.string('treasurer');
        table.string('secretary_treasurer');
        table.string('planning_manager');
        table.string('urban_planning_manager');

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
        table.text('physical_address_line1');
        table.text('physical_address_line2');
        table.text('postal_address_line1');
        table.text('postal_address_line2');
        table.string('postal_code');
        table.string('email');
        table.string('website');
        table.string('phone');
        table.string('fax');
        table.string('designation_code');
        table.string('designation');
        table.string('demonym');
        table.string('administrative_region');
        table.string('census_division');
        table.string('mrc');
        table.integer('mrc_id').references('id').inTable(mrcsTableName);
        table.string('regional_administration');
        table.string('outside_aboriginal_mrc');
        table.date('constitution_date');
        table.date('regime_change_date');
        table.decimal('area_km2', 10, 3);
        table.integer('decreed_population');
        table.date('next_election_date');
        table.string('election_type');
        table.string('election_type_description');
        table.string('election_mode');
        table.string('election_mode_description');
        table.string('territorial_division');
        table.string('metropolitan_community');
        table.text('constituencies');
        table.decimal('terrestrial_area', 10, 3);
        table.string('mayor');
        table.specificType('councillors', 'character varying[]'); // Array of councillor names
        table.string('director_general');
        table.string('public_security_director');
        table.string('treasurer');
        table.string('clerk');
        table.string('secretary_treasurer');
        table.string('police_director');
        table.string('fire_director');
        table.string('recreation_director');
        table.string('public_works_director');
        table.string('emergency_coordinator');
        table.string('urban_planning_manager');
        table.string('communications_director');
        table.string('permits_manager');
        table.string('building_inspector');

        // Geographic data
        table.specificType('geog', 'geography(MultiPolygon, 4326)');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('geog', undefined, 'GIST');
        table.index('code');
        table.index('code_int');
        table.index('name');
        table.index('mrc');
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
        table.text('physical_address_line1');
        table.text('physical_address_line2');
        table.text('postal_address_line1');
        table.text('postal_address_line2');
        table.string('postal_code');
        table.string('phone');
        table.string('fax');
        table.string('email');
        table.string('region');
        table.string('mrc');
        table.string('outside_aboriginal_mrc');
        table.string('metropolitan_community');
        table.string('demonym');
        table.string('website');
        table.date('constitution_date');
        table.date('election_date');
        table.string('president');
        table.string('director');
        table.specificType('councillors', 'character varying[]'); // Array of councillor names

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
