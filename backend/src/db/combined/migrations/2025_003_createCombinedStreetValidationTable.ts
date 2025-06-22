import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS) {
    throw new Error('DB_COMBINED_TABLE_STREET_VALIDATIONS is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;
const combinedStreetValidationsTableName = process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(combinedStreetValidationsTableName, (table) => {
        table.increments('id').primary();
        table
            .integer('combined_street_id')
            .unsigned()
            .nullable()
            .references('id')
            .inTable(combinedStreetsTableName);

        // Validation action
        table.string('action').notNullable(); // keep, replace, add_alternate, ignore_all, ignore_municipality, validate_later, edit
        table.string('action_details').nullable(); // Additional details about the action (e.g., edited name)

        // Similarity metrics at time of decision
        table.smallint('specific_similarity_percentage').nullable();
        table.smallint('global_similarity_percentage').nullable();

        // Municipality info
        table.integer('municipality_code').notNullable();

        table.boolean('related_to_property_registry').notNullable().defaultTo(false);
        table.boolean('related_to_quebec_odonyms').notNullable().defaultTo(false);
        table.boolean('related_to_openstreetmap').notNullable().defaultTo(false);
        table.boolean('related_to_stat_can_oda').notNullable().defaultTo(false);
        table.boolean('related_to_dgeq').notNullable().defaultTo(false);
        table.boolean('related_to_adresses_quebec').notNullable().defaultTo(false);

        table.string('old_normalized').nullable();
        table.string('new_normalized').nullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('combined_street_id');
        table.index('municipality_code');
        table.index('related_to_property_registry');
        table.index('related_to_quebec_odonyms');
        table.index('related_to_openstreetmap');
        table.index('related_to_stat_can_oda');
        table.index('related_to_dgeq');
        table.index('related_to_adresses_quebec');
        table.index('old_normalized');
        table.index('new_normalized');
        table.index('action');
    });

    return knex.raw(onUpdateTrigger(combinedStreetValidationsTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(combinedStreetValidationsTableName);
}
