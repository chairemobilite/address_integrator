import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS) {
    throw new Error('DB_COMBINED_TABLE_STREET_VALIDATIONS is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;
const combinedStreetValidationsTableName = process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS;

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
        table.integer('municipality_code').nullable(); // Nullable to support ignored/errored entries
        table.string('borough_code');

        // Original street information
        table.string('corrected').nullable(); // e.g. "Rue des Étoiles Ouest" - Nullable for ignored/errored entries
        table.string('normalized').notNullable(); // e.g. "rue des etoiles ouest"

        table.string('generic').nullable(); // e.g. "Rue"
        table.string('generic_normalized').nullable(); // e.g. "rue"
        table.string('specific').nullable(); // e.g. "Étoiles" (Core)
        table.string('specific_normalized').nullable(); // e.g. "etoiles"
        table.string('determinant').nullable(); // e.g. "des"
        table.string('determinant_normalized').nullable(); // e.g. "des"
        table.string('orientation').nullable(); // e.g. "Ouest"
        table.string('orientation_normalized').nullable(); // e.g. "ouest"
        table.string('discriminator').nullable(); // e.g. "(BOROUGH NAME or OLD MUNICIPALITY NAME)"
        table.string('discriminator_normalized').nullable(); // e.g. "(BOROUGH NAME or OLD MUNICIPALITY NAME)"

        table.string('postal_full_name').nullable();
        table.string('sign_name').nullable();
        table.string('postal_municipality_name').nullable();

        table.specificType('alt_names', 'character varying[]').nullable();

        // example: 100e Avenue => true, Rue des Fleurs => false
        table.boolean('is_number').notNullable().defaultTo(false);
        table.integer('number').nullable(); // e.g. 100 in "100e Avenue"
        table.string('number_suffix').nullable(); // e.g. "e" in "100e Avenue"

        // Street names as foreign keys from the respective views
        table.string('pr_name').nullable();
        table.string('osm_name').nullable();
        table.string('aq_name').nullable();
        table.string('oda_name').nullable();
        table.string('qo_name').nullable();
        // Other sources use IDs as foreign keys
        table.integer('dgeq_odonym_no_sequence').nullable();

        // Track which sources this street name appears in
        table.boolean('is_in_pr').notNullable().defaultTo(false);
        table.boolean('is_in_qo').notNullable().defaultTo(false);
        table.boolean('is_in_osm').notNullable().defaultTo(false);
        table.boolean('is_in_oda').notNullable().defaultTo(false);
        table.boolean('is_in_dgeq').notNullable().defaultTo(false);
        table.boolean('is_in_aq').notNullable().defaultTo(false);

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

        // Status tracking (consolidated from separate tables)
        table.boolean('is_ignored').notNullable().defaultTo(false);
        table.string('ignored_reason').nullable();
        table.boolean('is_errored').notNullable().defaultTo(false);
        table.string('error_reason').nullable();
        table.boolean('is_missing_discriminator').notNullable().defaultTo(false);

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('uuid');
        table.index('municipality_code');
        table.index('borough_code');
        table.index('normalized');

        table.index('pr_name');
        table.index('osm_name');
        table.index('aq_name');
        table.index('oda_name');
        table.index('dgeq_odonym_no_sequence');
        table.index('qo_name');

        table.index('is_in_pr');
        table.index('is_in_qo');
        table.index('is_in_osm');
        table.index('is_in_oda');
        table.index('is_in_dgeq');
        table.index('is_in_aq');

        // Status indexes
        table.index('is_ignored');
        table.index('is_errored');
        table.index('is_missing_discriminator');
    });

    // Create combined street validations table
    await knex.schema.createTable(combinedStreetValidationsTableName, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_street_id')
            .unsigned()
            .nullable()
            .references('id')
            .inTable(combinedStreetsTableName)
            .onDelete('CASCADE');

        // Validation action
        table.string('action').notNullable(); // keep, replace, add_alternate, ignore_all, ignore_municipality, validate_later, edit
        table.string('action_details').nullable(); // Additional details about the action (e.g., edited name)

        // Similarity metrics at time of decision
        table.smallint('specific_similarity_percentage').nullable();
        table.smallint('global_similarity_percentage').nullable();

        // Municipality info
        table.integer('municipality_code').notNullable();

        table.boolean('related_to_pr').notNullable().defaultTo(false);
        table.boolean('related_to_qo').notNullable().defaultTo(false);
        table.boolean('related_to_osm').notNullable().defaultTo(false);
        table.boolean('related_to_oda').notNullable().defaultTo(false);
        table.boolean('related_to_dgeq').notNullable().defaultTo(false);
        table.boolean('related_to_aq').notNullable().defaultTo(false);

        table.string('old_normalized').nullable();
        table.string('new_normalized').nullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('combined_street_id');
        table.index('municipality_code');
        table.index('related_to_pr');
        table.index('related_to_qo');
        table.index('related_to_osm');
        table.index('related_to_oda');
        table.index('related_to_dgeq');
        table.index('related_to_aq');
        table.index('old_normalized');
        table.index('new_normalized');
        table.index('action');
    });

    // Add update triggers to all tables
    await knex.raw(onUpdateTrigger(combinedStreetsTableName));
    await knex.raw(onUpdateTrigger(combinedStreetValidationsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order to handle foreign key constraints
    await knex.schema.dropTableIfExists(combinedStreetValidationsTableName);
    await knex.schema.dropTableIfExists(combinedStreetsTableName);
};
