import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

if (!process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES) {
    throw new Error('DB_OPENSTREETMAP_TABLE_ADDRESSES is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;
const addressesTableName = process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES;

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Add municipality_code column to streets table
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.integer('municipality_code').nullable();
        table.index('municipality_code');
    });

    // Add municipality_code column to addresses table
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.integer('municipality_code').nullable();
        table.index('municipality_code');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Remove municipality_code column from addresses table
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.dropIndex('municipality_code');
        table.dropColumn('municipality_code');
    });

    // Remove municipality_code column from streets table
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropIndex('municipality_code');
        table.dropColumn('municipality_code');
    });
};
