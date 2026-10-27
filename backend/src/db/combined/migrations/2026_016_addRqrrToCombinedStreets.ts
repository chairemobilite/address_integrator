import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS) {
    throw new Error('DB_COMBINED_TABLE_STREET_VALIDATIONS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const validationsTable = process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS;

/**
 * The RQRR (Référentiel québécois du réseau routier) is a street names source of the combined streets: its
 * odonym (`odonyme_recompose_normal_*`, with the discriminator) is `rqrr_name`, and it links the combined
 * street to its road segments on the map.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.string('rqrr_name');
        table.boolean('is_in_rqrr').notNullable().defaultTo(false);
        table.index('is_in_rqrr');
    });
    await knex.schema.alterTable(validationsTable, (table) => {
        table.boolean('related_to_rqrr').notNullable().defaultTo(false);
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropIndex('is_in_rqrr');
        table.dropColumn('rqrr_name');
        table.dropColumn('is_in_rqrr');
    });
    await knex.schema.alterTable(validationsTable, (table) => {
        table.dropColumn('related_to_rqrr');
    });
};
