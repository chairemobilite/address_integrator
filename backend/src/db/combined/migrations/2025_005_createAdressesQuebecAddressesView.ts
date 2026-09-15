import { Knex } from 'knex';

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const rqaSchema = process.env.DB_RQA_SCHEMA;
const rqaAddressesTable = process.env.DB_RQA_TABLE_ADDRESSES;
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;

const addressesViewName = 'rqa_addresses';

/**
 * Combined-schema view of current RQA address points joined to combined streets.
 * Filename is historical (knex migration name); the view replaced Adresses Québec.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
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
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c
            ON c.municipality_code = addr.municipality_code
            AND c.rqa_name = addr.odonyme_recompose_normal
        WHERE addr.numero_municipal IS NOT NULL
            AND addr.date_fin IS NULL
            AND (addr.etat IS NULL OR addr.etat <> 'Détruite')
        ORDER BY
            addr.municipality_code,
            addr.odonyme_recompose_normal,
            addr.numero_municipal,
            addr.numero_unite;
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
