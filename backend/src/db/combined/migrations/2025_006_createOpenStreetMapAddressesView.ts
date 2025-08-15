import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_SCHEMA) {
    throw new Error('DB_OPENSTREETMAP_SCHEMA is not set');
}

if (!process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES) {
    throw new Error('DB_OPENSTREETMAP_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const osmSchema = process.env.DB_OPENSTREETMAP_SCHEMA;
const osmAddressesTable = process.env.DB_OPENSTREETMAP_TABLE_ADDRESSES;
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const addressesViewName = 'osm_addresses';
const streetNamesViewName = 'osm_street_names_by_municipality_code';

export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
        SELECT
            addr.id as id,
            addr.osm_id as osm_id,
            c.id as combined_id,
            c.uuid as combined_uuid,
            -- Extract unit number from unit field
            CASE 
                WHEN addr.unit ~ '^[0-9]+' 
                THEN CAST(SUBSTRING(addr.unit FROM '^([0-9]+)') AS INTEGER)
                ELSE NULL
            END as unit_number,
            -- Extract unit number suffix from unit field
            CASE 
                WHEN addr.unit ~ '^[0-9]+[A-Za-z]'
                THEN SUBSTRING(addr.unit FROM '^[0-9]+([A-Za-z]+)')
                WHEN addr.unit ~ '^[A-Za-z]' 
                THEN addr.unit
                ELSE NULL
            END as unit_number_suffix,
            -- Extract civic number from housenumber
            CASE 
                WHEN addr.housenumber ~ '^[0-9]+' 
                THEN CAST(SUBSTRING(addr.housenumber FROM '^([0-9]+)') AS INTEGER)
                ELSE NULL
            END as civic_number,
            -- Extract civic number suffix from housenumber
            CASE 
                WHEN addr.housenumber ~ '^[0-9]+[A-Za-z]' 
                THEN SUBSTRING(addr.housenumber FROM '^[0-9]+([A-Za-z]+)')
                ELSE NULL
            END as civic_number_suffix,
            addr.municipality_code,
            addr.city as city_name,
            addr.borough as borough_name,
            addr.postcode as postal_code,
            -- Use validated street name from the street names view when available, otherwise fallback to original
            COALESCE(streets.street_name, addr.street) as osm_street_name,
            c.corrected as corrected_street_name,
            c.normalized as normalized_street_name
        FROM ${osmSchema}.${osmAddressesTable} addr
        LEFT JOIN ${osmSchema}.${streetNamesViewName} streets
            ON addr.municipality_code = streets.municipality_code
            AND addr.street = streets.street_name
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c
            ON addr.municipality_code = c.municipality_code
            AND c.osm_name = COALESCE(streets.street_name, addr.street)
        WHERE addr.municipality_code IS NOT NULL
            AND addr.street IS NOT NULL 
            AND addr.street != ''
            AND addr.housenumber IS NOT NULL
            AND addr.housenumber != ''
            AND addr.housenumber ~ '^[0-9]+' -- Ensure housenumber starts with a number
        ORDER BY
            addr.municipality_code,
            COALESCE(streets.street_name, addr.street),
            addr.housenumber,
            addr.unit;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
