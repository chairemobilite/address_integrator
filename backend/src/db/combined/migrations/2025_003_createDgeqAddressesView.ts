import { Knex } from 'knex';

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
}

if (!process.env.DB_DGEQ_TABLE_ADDRESSES) {
    throw new Error('DB_DGEQ_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_DGEQ_TABLE_MUNICIPALITIES) {
    throw new Error('DB_DGEQ_TABLE_MUNICIPALITIES is not set');
}

if (!process.env.DB_DGEQ_TABLE_ODONYMS) {
    throw new Error('DB_DGEQ_TABLE_ODONYMS is not set');
}

if (!process.env.DB_DGEQ_TABLE_POSTAL_CODES) {
    throw new Error('DB_DGEQ_TABLE_POSTAL_CODES is not set');
}

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const dgeqSchema = process.env.DB_DGEQ_SCHEMA;
const dgeqAddressesTable = process.env.DB_DGEQ_TABLE_ADDRESSES;
const dgeqMunicipalitiesTable = process.env.DB_DGEQ_TABLE_MUNICIPALITIES;
const dgeqOdonymsTable = process.env.DB_DGEQ_TABLE_ODONYMS;
const dgeqPostalCodesTable = process.env.DB_DGEQ_TABLE_POSTAL_CODES;
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const addressesViewName = 'dgeq_addresses';

export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
        SELECT
            DISTINCT ON (
                m.code_int,
                o.full_name_normal,
                addr.civic_number,
                addr.civic_number_suffix,
                addr.unit_number,
                addr.no_sequence,
                addr.postal_code
            )
            addr.no_sequence as no_sequence,
            o.no_sequence as no_sequence_odonym,
            c.id AS combined_id,
            c.uuid AS combined_uuid,
            CASE 
                WHEN addr.unit_number ~ '^[0-9]+$' THEN CAST(addr.unit_number AS INTEGER)
                ELSE NULL::INTEGER
            END as unit_number,
            addr.unit_number_suffix,
            CAST(addr.civic_number AS INTEGER) as civic_number,
            addr.civic_number_suffix,
            m.code_int as municipality_code,
            addr.postal_code,
            pc.municipality_name_postal,
            o.full_name_normal as dgeq_odonym_street_name,
            c.corrected AS corrected_street_name,
            c.normalized AS normalized_street_name
        FROM ${dgeqSchema}.${dgeqAddressesTable} addr
        LEFT JOIN ${dgeqSchema}.${dgeqOdonymsTable} o ON o.no_sequence = addr.no_sequence_odonym
        LEFT JOIN ${dgeqSchema}.${dgeqMunicipalitiesTable} m ON o.no_sequence_municipality = m.no_sequence
        LEFT JOIN ${dgeqSchema}.${dgeqPostalCodesTable} pc ON addr.postal_code = pc.postal_code
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c
            ON m.code_int = c.municipality_code
            AND o.no_sequence = c.dgeq_odonym_no_sequence
        WHERE m.code_int IS NOT NULL
            AND o.full_name_normal IS NOT NULL
            AND o.full_name_normal != ''
            AND addr.civic_number IS NOT NULL
            AND addr.civic_number ~ '^[0-9]+$' -- Ensure civic number is numeric
        ORDER BY
            m.code_int,
            o.full_name_normal,
            addr.civic_number,
            addr.civic_number_suffix,
            addr.unit_number,
            addr.no_sequence,
            addr.postal_code;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
