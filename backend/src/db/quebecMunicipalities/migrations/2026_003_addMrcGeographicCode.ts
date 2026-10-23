import { Knex } from 'knex';

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS is not set');
}

const mrcsTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_MRCS;

// MRC geographic code from the "Découpages administratifs" GPKG (mrc_s.mrs_co_mrc, ex: 14 for Kamouraska),
// distinct from the code column filled by the Répertoire des municipalités CSV (ex: AR140).
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(mrcsTableName, (table) => {
        table.integer('geographic_code').nullable().unique();
    });
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(mrcsTableName, (table) => {
        table.dropColumn('geographic_code');
    });
};
