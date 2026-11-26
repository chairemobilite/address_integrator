import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const indexName = `${streetsTable}_corrected_spelling_index`;

/**
 * Index of the combined streets whose corrected name differs from their RQRR name, by municipality and RQRR
 * name: the name of each RQRR road segment side is spelled as the corrected name of its combined street (see
 * `corrected_spelling_sql`), searched among these streets of its municipality. Without it, all the combined
 * streets of the municipality are read for each side, although few have such a name.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.index(['municipality_code', 'rqrr_name'], indexName, {
            predicate: knex.whereRaw('corrected <> rqrr_name AND NOT proposed_rqrr_discriminator'),
        });
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropIndex(['municipality_code', 'rqrr_name'], indexName);
    });
};
