import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS_IGNORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_IGNORED is not set');
}

const combinedStreetsIgnoredNamesTableName = process.env.DB_COMBINED_TABLE_STREETS_IGNORED;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(combinedStreetsIgnoredNamesTableName, (table) => {
        // Add a serial ID as the primary key
        table.increments('id').primary();

        // Main columns
        table.string('normalized').notNullable();
        table.integer('municipality_code').nullable();
        table.string('reason').nullable();

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('normalized');
        table.index('municipality_code');
    });

    // Add a unique constraint for municipality-specific ignores
    await knex.raw(`
        CREATE UNIQUE INDEX unique_street_municipality 
        ON "${combinedStreetsIgnoredNamesTableName}" (normalized, municipality_code) 
        WHERE municipality_code IS NOT NULL;
    `);

    // Add another unique constraint for global ignores
    await knex.raw(`
        CREATE UNIQUE INDEX unique_global_street 
        ON "${combinedStreetsIgnoredNamesTableName}" (normalized) 
        WHERE municipality_code IS NULL;
    `);

    return knex.raw(onUpdateTrigger(combinedStreetsIgnoredNamesTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(combinedStreetsIgnoredNamesTableName);
}
