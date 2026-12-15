import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const constraintName = `${streetsTable}_one_discriminator_check`;

/**
 * One discriminator at most in the name of a combined street: a name with two parts in parentheses, e.g.
 * `Boulevard Dagenais Ouest (Vimont) (Fabreville)`, is a discriminator added to a name that already has one
 * (see `upsert_combined_with_connection`). The ignored and errored names are source names kept as they are.
 * Fails when the table already has such names: they are to correct by hand first.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.check(
            "is_ignored OR is_errored OR (normalized !~ '\\(.*\\(' AND COALESCE(corrected, '') !~ '\\(.*\\(')",
            [],
            constraintName
        );
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropChecks(constraintName);
    });
};
