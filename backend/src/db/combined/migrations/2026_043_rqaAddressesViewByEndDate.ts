import { Knex } from 'knex';

if (!process.env.DB_COMBINED_SCHEMA || !process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_SCHEMA and DB_COMBINED_TABLE_STREETS must be set');
}
if (!process.env.DB_RQA_SCHEMA || !process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_SCHEMA and DB_RQA_TABLE_ADDRESSES must be set');
}

const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const rqaSchema = process.env.DB_RQA_SCHEMA;
const rqaAddressesTable = process.env.DB_RQA_TABLE_ADDRESSES;

/** SQL condition true when an address has ended: its end date is past (same as `is_ended_sql` in the backend) */
const IS_ENDED_SQL = '(addr.date_fin IS NOT NULL AND addr.date_fin <= now())';

/**
 * Replace the view of the RQA addresses (see 2026_011_replaceAdressesQuebecWithRqa), with the addresses kept by
 * `currentSql`
 * @param knex Knex instance
 * @param currentSql SQL condition true when the address `addr` is current
 */
const replaceView = (knex: Knex, currentSql: string): Knex.Raw =>
    knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.rqa_addresses AS
        SELECT
            addr.identifiant_unique_adresse AS rqa_id,
            c.id AS combined_id,
            c.uuid AS combined_uuid,
            CAST(
                CASE
                    WHEN addr.numero_unite ~ '^[0-9]+' THEN substring(addr.numero_unite from '^([0-9]+)')
                    ELSE NULL
                END AS INTEGER
            ) AS unit_number,
            addr.numero_municipal AS civic_number,
            CASE
                WHEN addr.numero_municipal_suffixe IS NOT NULL
                    AND addr.numero_municipal_suffixe !~ '^[0-9]+$'
                THEN addr.numero_municipal_suffixe
                ELSE NULL
            END AS civic_number_suffix,
            addr.municipality_code AS address_municipality_code,
            c.municipality_code AS combined_municipality_code,
            addr.odonyme_recompose_normal AS street_name,
            addr.code_postal AS address_postal_code,
            addr.numero_unite AS unit_label,
            c.corrected AS corrected_street_name,
            c.normalized AS normalized_street_name
        FROM ${rqaSchema}.${rqaAddressesTable} addr
        LEFT JOIN ${combinedSchema}.${streetsTable} c
            ON c.municipality_code = addr.municipality_code
            AND c.rqa_name = addr.odonyme_recompose_normal
        WHERE addr.numero_municipal IS NOT NULL
            AND ${currentSql}
            AND (addr.etat IS NULL OR addr.etat <> 'Détruite')
    `);

/**
 * RQA addresses whose end date (`date_fin`) is not past: an address with a later end date is current until then
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await replaceView(knex, `NOT ${IS_ENDED_SQL}`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await replaceView(knex, 'addr.date_fin IS NULL');
};
