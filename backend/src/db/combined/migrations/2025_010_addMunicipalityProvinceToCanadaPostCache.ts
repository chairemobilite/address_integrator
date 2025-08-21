import { Knex } from 'knex';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

const canadaPostCacheTable = 'canada_post_cache';

export const up = async function (knex: Knex): Promise<void> {
    // Add municipality and province columns to Canada Post cache table
    await knex.schema.alterTable(canadaPostCacheTable, (table) => {
        // Add parsed municipality and province from description field
        table
            .string('cp_municipality')
            .nullable()
            .comment('Municipality parsed from CP description field');
        table.string('cp_province').nullable().comment('Province parsed from CP description field');
    });
};

export const down = async function (knex: Knex): Promise<void> {
    // Remove the new columns
    await knex.schema.alterTable(canadaPostCacheTable, (table) => {
        table.dropColumn('cp_municipality');
        table.dropColumn('cp_province');
    });
};
