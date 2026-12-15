import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const oneDiscriminatorConstraintName = `${streetsTable}_one_discriminator_check`;
const constraintName = `${streetsTable}_discriminator_parentheses_check`;
/**
 * A name without parentheses, or with one part in parentheses, last. Without `?`, which Knex reads as a
 * binding.
 */
const namePattern = '^[^()]*( \\([^()]+\\)){0,1}$';

/**
 * Parentheses in the name of a combined street only for its discriminator, last in the name, e.g.
 * `Boulevard Dagenais Ouest (Vimont)`: they separate the discriminator from the name (see
 * `upsert_combined_with_connection`). Replaces the check of one discriminator at most, which it includes.
 * The ignored and errored names are source names kept as they are. Fails when the table already has other
 * names with parentheses: they are to correct by hand first.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropChecks(oneDiscriminatorConstraintName);
        table.check(
            `is_ignored OR is_errored OR (normalized ~ '${namePattern}' AND COALESCE(corrected, '') ~ '${namePattern}' ` +
                "AND (normalized !~ '\\(' OR discriminator IS NOT NULL))",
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
        table.check(
            "is_ignored OR is_errored OR (normalized !~ '\\(.*\\(' AND COALESCE(corrected, '') !~ '\\(.*\\(')",
            [],
            oneDiscriminatorConstraintName
        );
    });
};
