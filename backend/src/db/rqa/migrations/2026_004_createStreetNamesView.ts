import { Knex } from 'knex';

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

const addressesTableName = process.env.DB_RQA_TABLE_ADDRESSES;
const rqaSchema = process.env.DB_RQA_SCHEMA;
const viewName = 'rqa_street_names_by_municipality_code';

/**
 * Unique official street names per municipality, excluding retired/destroyed addresses.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE MATERIALIZED VIEW "${rqaSchema}"."${viewName}" AS
        SELECT
            municipality_code,
            odonyme_recompose_normal AS street_name,
            array_agg(identifiant_unique_adresse) AS address_ids,
            COUNT(*)::INTEGER AS address_count,
            AVG(latitude) AS latitude,
            AVG(longitude) AS longitude
        FROM "${rqaSchema}"."${addressesTableName}"
        WHERE
            odonyme_recompose_normal IS NOT NULL
            AND odonyme_recompose_normal != ''
            AND municipality_code IS NOT NULL
            AND date_fin IS NULL
            AND (etat IS NULL OR etat <> 'Détruite')
        GROUP BY municipality_code, odonyme_recompose_normal
        ORDER BY municipality_code, odonyme_recompose_normal;
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_street_name
        ON "${rqaSchema}"."${viewName}" (street_name);
    `);

    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_municipality_code
        ON "${rqaSchema}"."${viewName}" (municipality_code);
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP INDEX IF EXISTS "${rqaSchema}".idx_${viewName}_street_name;`);
    await knex.raw(`DROP INDEX IF EXISTS "${rqaSchema}".idx_${viewName}_municipality_code;`);
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${rqaSchema}"."${viewName}";`);
};
