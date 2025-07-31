import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS_IGNORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_IGNORED is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_ERRORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_ERRORED is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR) {
    throw new Error('DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR is not set');
}

const ignoredTableName = process.env.DB_COMBINED_TABLE_STREETS_IGNORED;
const erroredTableName = process.env.DB_COMBINED_TABLE_STREETS_ERRORED;
const missingDiscriminatorTableName =
    process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(missingDiscriminatorTableName);
    await knex.schema.dropTableIfExists(erroredTableName);
    await knex.schema.dropTableIfExists(ignoredTableName);
}

export async function down(knex: Knex): Promise<void> {
    // Recreate the ignored table
    await knex.schema.createTable(ignoredTableName, (table) => {
        table.increments('id').primary();
        table.string('normalized').notNullable();
        table.integer('municipality_code').nullable();
        table.string('reason').nullable();
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        table.index('normalized');
        table.index('municipality_code');
    });

    // Add unique constraints for ignored table
    await knex.raw(`
        CREATE UNIQUE INDEX unique_street_municipality_ignored
        ON "${ignoredTableName}" (normalized, municipality_code) 
        WHERE municipality_code IS NOT NULL;
    `);

    await knex.raw(`
        CREATE UNIQUE INDEX unique_global_street_ignored
        ON "${ignoredTableName}" (normalized) 
        WHERE municipality_code IS NULL;
    `);

    // Recreate the errored table
    await knex.schema.createTable(erroredTableName, (table) => {
        table.increments('id').primary();
        table.string('normalized').notNullable();
        table.integer('municipality_code').notNullable();
        table.string('borough_code').nullable();
        table.string('reason').nullable();

        table.string('property_registry_name').nullable();
        table.string('openstreetmap_name').nullable();
        table.string('aq_route_name').nullable();
        table.string('stat_can_oda_name').nullable();
        table.string('quebec_odonym_name').nullable();
        table.integer('dgeq_odonym_no_sequence').nullable();

        table.boolean('in_property_registry').notNullable().defaultTo(false);
        table.boolean('in_quebec_odonyms').notNullable().defaultTo(false);
        table.boolean('in_openstreetmap').notNullable().defaultTo(false);
        table.boolean('in_stat_can_oda').notNullable().defaultTo(false);
        table.boolean('in_dgeq').notNullable().defaultTo(false);
        table.boolean('in_adresses_quebec').notNullable().defaultTo(false);

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        table.index('municipality_code');
        table.index('borough_code');
        table.index('normalized');
    });

    // Recreate the missing discriminator table
    await knex.schema.createTable(missingDiscriminatorTableName, (table) => {
        table.increments('id').primary();
        table.string('normalized').notNullable();
        table.integer('municipality_code').notNullable();
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        table.index('normalized');
        table.index('municipality_code');
        table.unique(['normalized', 'municipality_code']);
    });
}
