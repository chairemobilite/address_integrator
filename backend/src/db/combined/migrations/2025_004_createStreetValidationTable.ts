import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_VALIDATION) {
    throw new Error('DB_COMBINED_TABLE_STREETS_VALIDATION is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;
const streetValidationActionsTableName = process.env.DB_COMBINED_TABLE_STREETS_VALIDATION;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(streetValidationActionsTableName, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_street_id')
            .unsigned()
            .nullable()
            .references('id')
            .inTable(combinedStreetsTableName);

        // Original street information
        table.string('street_name').notNullable(); // e.g. "Rue des Étoiles Ouest"
        table.string('normalized_street_name').notNullable(); // e.g. "rue des etoiles ouest"
        table.string('generic').nullable(); // e.g. "Rue"
        table.string('specific').notNullable(); // e.g. "Étoiles" (Core)
        table.string('determinant').nullable(); // e.g. "des"
        table.string('orientation').nullable(); // e.g. "Ouest"

        // example: 100e Avenue => true, Rue des Fleurs => false
        table.boolean('is_number').notNullable().defaultTo(false);
        table.integer('number').nullable(); // e.g. 100 in "100e Avenue"
        table.string('number_suffix').nullable(); // e.g. "e" in "100e Avenue"

        // Street names as foreign keys from the respective views
        table.string('property_registry_street_name').nullable();
        table.string('openstreetmap_street_name').nullable();

        // Other sources use IDs as foreign keys
        table.integer('quebec_odonym_id').unsigned().nullable();
        table.integer('stat_can_oda_id').unsigned().nullable();
        table.integer('dgeq_odonym_id').unsigned().nullable();
        table.integer('adresses_quebec_street_id').unsigned().nullable();

        // Track which sources this street name appears in
        table.boolean('in_property_registry').notNullable().defaultTo(false);
        table.boolean('in_quebec_odonyms').notNullable().defaultTo(false);
        table.boolean('in_openstreetmap').notNullable().defaultTo(false);
        table.boolean('in_stat_can_oda').notNullable().defaultTo(false);
        table.boolean('in_dgeq').notNullable().defaultTo(false);
        table.boolean('in_adresses_quebec').notNullable().defaultTo(false);

        // Validation action
        table.string('action').notNullable(); // keep, replace, add_alternate, ignore_all, ignore_municipality, validate_later, edit
        table.string('action_details').nullable(); // Additional details about the action (e.g., edited name)

        // If replaced or added as alternate, reference to the street it was matched with
        table
            .integer('matched_with_street_id')
            .unsigned()
            .nullable()
            .references('id')
            .inTable('combined_streets');

        // Similarity metrics at time of decision
        table.float('core_similarity_percentage').nullable();
        table.float('global_similarity_percentage').nullable();

        // Municipality info
        table.integer('municipality_code').notNullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('combined_street_id');
        table.index('municipality_code');
        table.index('action');
        table.index('property_registry_street_name');
        table.index('openstreetmap_street_name');
        table.index('quebec_odonym_id');
        table.index('stat_can_oda_id');
        table.index('dgeq_odonym_id');
        table.index('adresses_quebec_street_id');
        table.index('street_name');
        table.index('normalized_street_name');
    });

    return knex.raw(onUpdateTrigger(streetValidationActionsTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.raw('DROP VIEW IF EXISTS street_validation_summary');
    await knex.schema.dropTableIfExists('street_validation_actions');
}
