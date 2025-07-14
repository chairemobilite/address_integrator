import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR) {
    throw new Error('DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_SCHEMA is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES is not set');
}

const combinedStreetsMissingDiscriminatorTableName =
    process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR;
const municipalitiesTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_SCHEMA +
    '.' +
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.createTable(combinedStreetsMissingDiscriminatorTableName, (table) => {
        // Add a serial ID as the primary key
        table.increments('id').primary();

        // Main columns
        table.string('normalized').notNullable();
        table.integer('municipality_code').notNullable();

        // Foreign key constraint
        table
            .foreign('municipality_code')
            .references('code_int')
            .inTable(municipalitiesTableName)
            .onDelete('CASCADE');

        // Timestamps
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('normalized');
        table.index('municipality_code');

        // Unique constraint to prevent duplicates
        table.unique(['normalized', 'municipality_code']);
    });

    return knex.raw(onUpdateTrigger(combinedStreetsMissingDiscriminatorTableName));
}

export async function down(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(combinedStreetsMissingDiscriminatorTableName);
}
