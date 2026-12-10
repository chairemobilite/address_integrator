import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const constraintName = `${streetsTable}_municipality_normalized_unique`;

/**
 * One combined street per normalized name in a municipality: a street is saved after looking for its
 * normalized name among the combined streets of the municipality (see `upsert_combined_with_connection`), which
 * two validations running at once could both find missing. Fails when the table already has such duplicates:
 * they are to merge by hand first. The streets without municipality are not concerned.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.unique(['municipality_code', 'normalized'], { indexName: constraintName });
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropUnique(['municipality_code', 'normalized'], constraintName);
    });
};
