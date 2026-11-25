import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const indexName = `${streetsTable}_proposed_sections_index`;

/**
 * Index of the sections with a discriminator to propose to the RQRR (`proposed_rqrr_discriminator`) by
 * municipality: the name of each RQRR road segment side is the one of its section, searched among the
 * sections of its municipality. Without it, all the combined streets of the municipality are read for each
 * side, although few municipalities have such sections.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.index(['municipality_code'], indexName, {
            predicate: knex.whereRaw('proposed_rqrr_discriminator'),
        });
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropIndex(['municipality_code'], indexName);
    });
};
