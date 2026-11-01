import { Knex } from 'knex';

if (!process.env.DB_QUEBEC_ODONYMS_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_QUEBEC_ODONYMS_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_QUEBEC_ODONYMS_TABLE_REPORTED_DIFFERENCES;

/**
 * Corrections of Odonymie Québec to send to the Commission de toponymie (exported as GeoJSON with the
 * geometry of the RQRR road segments), reported during the street validation, like the RQRR corrections
 * sent to the ministry (see the rqrr `2026_005_createReportedDifferences` migration).
 *
 * `kind`: `missing_discriminator` when the Odonymie Québec `odonym` has no discriminator while the RQRR
 * streets of this name have one (`rqrr_names`, e.g. `Chemin de Gros-Cap (Cap-aux-Meules)` for
 * `Chemin de Gros-Cap`). `note` details the correction. `reported_at` is set once the report is sent.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.integer('municipality_code').notNullable();
        table.string('odonym').notNullable();
        table.primary(['municipality_code', 'odonym']);
        table.enu('kind', ['missing_discriminator']).notNullable();
        table.specificType('rqrr_names', 'text[]').notNullable();
        table.text('note');
        table.timestamp('reported_at');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    return knex.schema.dropTable(tableName);
};
