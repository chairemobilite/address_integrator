import { Knex } from 'knex';

if (!process.env.DB_STAT_CAN_ODA_SCHEMA) {
    throw new Error('DB_STAT_CAN_ODA_SCHEMA is not set');
}

if (!process.env.DB_STAT_CAN_ODA_TABLE) {
    throw new Error('DB_STAT_CAN_ODA_TABLE is not set');
}

const odaSchema = process.env.DB_STAT_CAN_ODA_SCHEMA;
const odaTable = process.env.DB_STAT_CAN_ODA_TABLE;
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const addressesViewName = 'oda_addresses';
const streetNamesViewName = 'oda_street_names_by_municipality_code';

export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
        SELECT
            oda.id as id,
            oda.original_id as original_id,
            c.id as combined_id,
            c.uuid as combined_uuid,
            -- Extract unit number from unit_number_with_suffix field
            CASE 
                WHEN oda.unit_number_with_suffix ~ '^[0-9]+' 
                THEN CAST(SUBSTRING(oda.unit_number_with_suffix FROM '^([0-9]+)') AS INTEGER)
                ELSE NULL
            END as unit_number,
            -- Extract unit number suffix from unit_number_with_suffix field
            CASE 
                WHEN oda.unit_number_with_suffix ~ '^[0-9]+[A-Za-z]' 
                THEN SUBSTRING(oda.unit_number_with_suffix FROM '^[0-9]+([A-Za-z]+)')
                WHEN oda.unit_number_with_suffix ~ '^[A-Za-z]' 
                THEN oda.unit_number_with_suffix
                ELSE NULL
            END as unit_number_suffix,
            -- Extract civic number from civic_number_with_suffix
            CASE 
                WHEN oda.civic_number_with_suffix ~ '^[0-9]+' 
                THEN CAST(SUBSTRING(oda.civic_number_with_suffix FROM '^([0-9]+)') AS INTEGER)
                ELSE NULL
            END as civic_number,
            -- Extract civic number suffix from civic_number_with_suffix
            CASE 
                WHEN oda.civic_number_with_suffix ~ '^[0-9]+[A-Za-z]' 
                THEN SUBSTRING(oda.civic_number_with_suffix FROM '^[0-9]+([A-Za-z]+)')
                ELSE NULL
            END as civic_number_suffix,
            -- Use validated street name from the street names view when available, otherwise fallback to original
            COALESCE(streets.street_name, oda.full_street_name) as street_name,
            oda.city as city_name,
            oda.postal_code,
            -- Derive municipality code from the street names view (spatial join)
            streets.municipality_code,
            c.corrected as corrected_street_name,
            c.normalized as normalized_street_name
        FROM ${odaSchema}.${odaTable} oda
        LEFT JOIN ${odaSchema}.${streetNamesViewName} streets
            ON oda.id = ANY(streets.address_ids)
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c
            ON oda.full_street_name = c.oda_name
        WHERE oda.civic_number_with_suffix IS NOT NULL
            AND oda.civic_number_with_suffix != ''
            AND oda.civic_number_with_suffix ~ '^[0-9]+' -- Ensure civic number starts with a number
            AND oda.full_street_name IS NOT NULL
            AND oda.full_street_name != ''
        ORDER BY
            streets.municipality_code,
			COALESCE(streets.street_name, oda.full_street_name),
            oda.civic_number_with_suffix,
			COALESCE(oda.unit_number_with_suffix, '');
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
