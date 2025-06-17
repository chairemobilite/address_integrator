import { Knex } from 'knex';

// Table names from environment variables with defaults
const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS || 'combined_streets';

export const up = async function (knex: Knex): Promise<void> {
    // Add alt_names array column to combined_streets table
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        // Add alt_names as a text array column
        table
            .specificType('alt_names', 'character varying[]')
            .nullable()
            .comment('Array of alternative street names');

        // Add index for better query performance on alt_names
        table.index('alt_names', 'idx_combined_streets_alt_names');
    });
};

export const down = async function (knex: Knex): Promise<void> {
    // Remove alt_names column and its index
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        table.dropIndex('idx_combined_streets_alt_names');
        table.dropColumn('alt_names');
    });
};
