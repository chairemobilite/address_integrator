import { Knex } from 'knex';

if (!process.env.DB_DGEQ_SCHEMA) {
    throw new Error('DB_DGEQ_SCHEMA is not set');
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

if (!process.env.DB_DGEQ_TABLE_ADDRESSES) {
    throw new Error('DB_DGEQ_TABLE_ADDRESSES is not set');
}

const dgeqSchema = process.env.DB_DGEQ_SCHEMA;

// Table names from environment variables with defaults
const municipalitiesTableName = process.env.DB_DGEQ_TABLE_MUNICIPALITIES;
const odonymsTableName = process.env.DB_DGEQ_TABLE_ODONYMS;
const addressesTableName = process.env.DB_DGEQ_TABLE_ADDRESSES;
const postalCodesTableName = process.env.DB_DGEQ_TABLE_POSTAL_CODES;
const viewName = 'dgeq_addresses_formatted';

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    // Create view for unique street names by municipality code with array of route IDs and address counts
    await knex.raw(`
         CREATE VIEW ${viewName} AS SELECT a.no_sequence,
    (((((((
        CASE
            WHEN a.unit_number IS NOT NULL THEN a.unit_number::text || '-'::text
            ELSE ''::text
        END || a.civic_number::text) || COALESCE(a.civic_number_suffix, ''::character varying)::text) || ' '::text) || o.full_name_postal_abbreviated::text) || ' '::text) || pc.municipality_name_postal::text) || ' '::text) || a.postal_code::text AS full_postal_address,
    a.unit_number,
    a.civic_number,
    a.civic_number_suffix,
    o.full_name_postal_abbreviated AS postal_street_name,
    a.postal_code,
    pc.municipality_name,
    pc.municipality_name_postal,
    a.no_sequence_odonym,
    m.code_int AS municipality_code
   FROM ${addressesTableName} a
     LEFT JOIN ${odonymsTableName} o ON o.no_sequence = a.no_sequence_odonym
     LEFT JOIN ${postalCodesTableName} pc ON pc.postal_code::text = a.postal_code::text
     LEFT JOIN ${municipalitiesTableName} m ON m.no_sequence = o.no_sequence_municipality
  WHERE a.address_category IS NULL
  GROUP BY a.no_sequence, a.no_sequence_odonym, a.unit_number, a.civic_number, a.civic_number_suffix, o.full_name_postal_abbreviated, pc.municipality_name, pc.municipality_name_postal, a.postal_code, m.code_int
  ORDER BY m.code_int, o.full_name_postal_abbreviated, a.civic_number, a.unit_number;
    `);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    // Drop the view
    await knex.raw(`DROP VIEW IF EXISTS "${dgeqSchema}".${viewName};`);
};
