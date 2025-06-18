import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

// Table names from environment variables with defaults
const municipalitiesTableName = process.env.DB_DGEQ_TABLE_MUNICIPALITIES || 'municipalities';
const odonymsTableName = process.env.DB_DGEQ_TABLE_ODONYMS || 'odonyms';
const addressesTableName = process.env.DB_DGEQ_TABLE_ADDRESSES || 'addresses';
const elementCodesTableName = process.env.DB_DGEQ_TABLE_ELEMENT_CODES || 'element_codes';
const odonymComponentsTableName =
    process.env.DB_DGEQ_TABLE_ODONYM_COMPONENTS || 'odonym_components';
const elementCodeValuesTableName =
    process.env.DB_DGEQ_TABLE_ELEMENT_CODE_VALUES || 'element_code_values';
const postalCodesTableName = process.env.DB_DGEQ_TABLE_POSTAL_CODES || 'postal_codes';
const mrcsTableName = process.env.DB_DGEQ_TABLE_MRCS || 'mrcs';
const administrativeRegionsTableName =
    process.env.DB_DGEQ_TABLE_ADMINISTRATIVE_REGIONS || 'administrative_regions';

export const up = async function (knex: Knex): Promise<void> {
    // Create element codes table
    await knex.schema.createTable(elementCodesTableName, (table) => {
        table.string('shortname').primary();
        table.string('description');
        table.integer('max_length');
        table.integer('max_length_description');
    });

    // Create element code values table
    await knex.schema.createTable(elementCodeValuesTableName, (table) => {
        table.string('shortname');
        table.string('value');
        table.string('active');
        table.date('start_date');
        table.string('description');

        // Add composite primary key
        table.primary(['shortname', 'value']);

        // Add indexes
        table.index('shortname');
        table.index('value');
    });

    // Create administrative regions table
    await knex.schema.createTable(administrativeRegionsTableName, (table) => {
        table.integer('id').primary();
        table.string('code').notNullable().unique();
        table.string('name');
        table.string('sortable_name');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('code');
        table.index('name');
        table.index('sortable_name');
    });

    // Create MRCs table
    await knex.schema.createTable(mrcsTableName, (table) => {
        table.integer('id').primary();
        table.string('name');
        table.string('sortable_name');
        table.integer('code').notNullable().unique();
        table.string('category');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('name');
        table.index('sortable_name');
        table.index('code');
        table.index('category');
    });

    // Create municipalities table
    await knex.schema.createTable(municipalitiesTableName, (table) => {
        table.integer('no_sequence').primary();
        table.string('name');
        table.string('sortable_name');
        table.string('code');
        table.integer('code_int');
        table.string('code_designation');
        table.string('code_status');
        table.date('last_update');
        table
            .string('code_region_administrative')
            .references('code')
            .inTable(administrativeRegionsTableName);
        table
            .integer('parent_no_sequence')
            .references('no_sequence')
            .inTable(municipalitiesTableName);
        table.integer('mrc_id').references('id').inTable(mrcsTableName);

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('name');
        table.index('sortable_name');
        table.index('code');
        table.index('code_int');
        table.index('code_designation');
        table.index('code_status');
        table.index('code_region_administrative');
        table.index('parent_no_sequence');
        table.index('mrc_id');
    });

    // Create odonym components table
    await knex.schema.createTable(odonymComponentsTableName, (table) => {
        table.string('code_generique').notNullable();
        table.string('format').notNullable();
        table.string('name');
        table.string('position');
        table.string('prefix_alone');
        table.string('prefix_first');
        table.string('prefix_second');
        table.string('is_street');
        table.string('postal_name');
        table.string('language');

        // Use composite primary key of code_generique and format
        table.primary(['code_generique', 'format']);

        // Add indexes
        table.index('code_generique');
        table.index('format');
        table.index('name');
        table.index('position');
        table.index('is_street');
        table.index('language');
    });

    // Create odonyms table
    await knex.schema.createTable(odonymsTableName, (table) => {
        table.integer('no_sequence').primary();
        table
            .integer('no_sequence_municipality')
            .references('no_sequence')
            .inTable(municipalitiesTableName);
        table.string('name');
        table.string('sortable_name');
        table.string('component_code'); // references odonym_components.code_generique, but the key is using both code and format, so not unique separately
        table.string('component_format'); // references odonym_components.format
        table.string('is_officialized');
        table.date('last_update');
        table.string('type_odonym');
        table.string('code_liaison');
        table.string('orientation');
        table.integer('official_no_sequence').references('no_sequence').inTable(odonymsTableName);
        table.string('full_name_indexing');
        table.string('full_name_normal');
        table.string('full_name_postal_abbreviated');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('name');
        table.index('sortable_name');
        table.index('component_code');
        table.index('component_format');
        table.index('no_sequence_municipality');
        table.index('full_name_normal');
        table.index('full_name_postal_abbreviated');
        table.index('official_no_sequence');
    });

    // Create addresses table
    await knex.schema.createTable(addressesTableName, (table) => {
        table.integer('no_sequence').primary();
        table.integer('no_sequence_odonym').references('no_sequence').inTable(odonymsTableName);
        table.string('postal_code');
        table.string('civic_number');
        table.string('civic_number_suffix');
        table.string('unit_number');
        table.string('unit_number_suffix');
        table.string('address_category');
        table.string('address_validity');
        table.date('last_update');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('no_sequence_odonym');
        table.index('postal_code');
        table.index('civic_number');
    });

    // Create postal codes table
    await knex.schema.createTable(postalCodesTableName, (table) => {
        table.integer('no_sequence').primary();
        table.string('postal_code');
        table
            .integer('no_sequence_municipality')
            .references('no_sequence')
            .inTable(municipalitiesTableName);
        table.integer('no_sequence_postal');
        table.integer('no_sequence_odonym').references('no_sequence').inTable(odonymsTableName);
        table.string('municipality_name');
        table.string('municipality_sortable_name');
        table.string('municipality_code_designation');
        table.string('odonym_name');
        table.string('odonym_sortable_name');
        table.string('odonym_component_code');
        table.string('odonym_code_liaison');
        table.string('odonym_orientation');
        table.string('municipality_name_postal');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('postal_code');
        table.index('no_sequence_municipality');
        table.index('no_sequence_odonym');
    });

    // Add update triggers to all tables
    await knex.raw(onUpdateTrigger(municipalitiesTableName));
    await knex.raw(onUpdateTrigger(odonymsTableName));
    await knex.raw(onUpdateTrigger(addressesTableName));
    await knex.raw(onUpdateTrigger(postalCodesTableName));
    await knex.raw(onUpdateTrigger(mrcsTableName));
    await knex.raw(onUpdateTrigger(administrativeRegionsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order to handle foreign key constraints
    await knex.schema.dropTable(administrativeRegionsTableName);
    await knex.schema.dropTable(mrcsTableName);
    await knex.schema.dropTable(postalCodesTableName);
    await knex.schema.dropTable(elementCodeValuesTableName);
    await knex.schema.dropTable(odonymComponentsTableName);
    await knex.schema.dropTable(elementCodesTableName);
    await knex.schema.dropTable(addressesTableName);
    await knex.schema.dropTable(odonymsTableName);
    await knex.schema.dropTable(municipalitiesTableName);
};
