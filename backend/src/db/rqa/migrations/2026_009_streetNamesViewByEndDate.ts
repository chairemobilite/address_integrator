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

/** SQL condition true when an address has ended: its end date is past (same as `is_ended_sql` in the backend) */
const IS_ENDED_SQL = '(date_fin IS NOT NULL AND date_fin <= now())';

/**
 * Recreate the street names view (see 2026_004_createStreetNamesView), with the addresses kept by `currentSql`
 * @param knex Knex instance
 * @param currentSql SQL condition true when an address is current
 */
const recreateView = async (knex: Knex, currentSql: string): Promise<void> => {
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS "${rqaSchema}"."${viewName}"`);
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
            AND ${currentSql}
            AND (etat IS NULL OR etat <> 'Détruite')
        GROUP BY municipality_code, odonyme_recompose_normal
        ORDER BY municipality_code, odonyme_recompose_normal
    `);
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_street_name
        ON "${rqaSchema}"."${viewName}" (street_name)
    `);
    await knex.raw(`
        CREATE INDEX IF NOT EXISTS idx_${viewName}_municipality_code
        ON "${rqaSchema}"."${viewName}" (municipality_code)
    `);
};

/**
 * Street names of the addresses whose end date (`date_fin`) is not past: an address with a later end date is current
 * until then. The view is materialized: `now()` is the time of its last refresh, done by the RQA import.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await recreateView(knex, `NOT ${IS_ENDED_SQL}`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await recreateView(knex, 'date_fin IS NULL');
};
