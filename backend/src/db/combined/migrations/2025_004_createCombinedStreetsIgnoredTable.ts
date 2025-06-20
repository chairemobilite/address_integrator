import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS_IGNORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_IGNORED is not set');
}

const combinedStreetsIgnoredNamesTableName = process.env.DB_COMBINED_TABLE_STREETS_IGNORED;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(combinedStreetsIgnoredNamesTableName, (table) => {
        // Primary columns
        table.string('homogenized_street_name').notNullable();
        table.integer('municipality_code').nullable();

        // Reason for ignoring
        table.string('reason').nullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Primary key on both columns, allowing municipality_code to be null
        // This means we can have a global ignore (null municipality_code) and
        // municipality-specific ignores for the same street name
        table.primary(['homogenized_street_name', 'municipality_code']);

        // Indexes
        table.index('homogenized_street_name');
        table.index('municipality_code');
    });

    return knex.raw(onUpdateTrigger(combinedStreetsIgnoredNamesTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(combinedStreetsIgnoredNamesTableName);
}
