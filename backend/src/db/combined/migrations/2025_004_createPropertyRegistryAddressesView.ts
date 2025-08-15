import { Knex } from 'knex';

if (!process.env.DB_PROPERTY_REGISTRY_SCHEMA) {
    throw new Error('DB_PROPERTY_REGISTRY_SCHEMA is not set');
}

if (!process.env.DB_PROPERTY_REGISTRY_TABLE) {
    throw new Error('DB_PROPERTY_REGISTRY_TABLE is not set');
}

if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const prefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX;
if (prefix === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const addressesViewName = 'pr_addresses';
const streetNamesViewName = 'pr_street_names_by_municipality_code';

const propertyRegistrySchema = process.env.DB_PROPERTY_REGISTRY_SCHEMA;
const propertyRegistryTable = process.env.DB_PROPERTY_REGISTRY_TABLE;
const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
const tableNamePrefix = prefix ? `${prefix}_` : '';
const codeGeneriqueAdresseTableName = tableNamePrefix + 'code_generique_adresse';
const codeLienAdresseTableName = tableNamePrefix + 'code_lien_adresse';
const codeOrientationAdresseTableName = tableNamePrefix + 'code_orientation_adresse';
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;

export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
        SELECT
            pr.id_provinc as id_provinc,
            c.id as combined_id,
            c.uuid as combined_uuid,
            -- Combine app_number with numeric civic letters for unit_number
            CASE
                WHEN addr.address_app_number IS NOT NULL THEN
                    CASE 
                        WHEN addr.address_civic_letter_start IS NOT NULL AND addr.address_civic_letter_start ~ '^[0-9]+$' THEN
                            CONCAT(addr.address_app_number, '-', addr.address_civic_letter_start)
                        WHEN addr.address_civic_letter_end IS NOT NULL AND addr.address_civic_letter_end ~ '^[0-9]+$' THEN
                            CONCAT(addr.address_app_number, '-', addr.address_civic_letter_end)
                        ELSE
                            addr.address_app_number
                    END
                WHEN addr.address_civic_letter_start IS NOT NULL AND addr.address_civic_letter_start ~ '^[0-9]+$' THEN
                    addr.address_civic_letter_start
                WHEN addr.address_civic_letter_end IS NOT NULL AND addr.address_civic_letter_end ~ '^[0-9]+$' THEN
                    addr.address_civic_letter_end
                ELSE
                    addr.address_app_number
            END AS unit_number,
            addr.address_civic_number_start as civic_number_start,
            addr.address_civic_number_end as civic_number_end,
            addr.address_civic_letter_start as civic_number_suffix_start,
            addr.address_civic_letter_end as civic_number_suffix_end,
            CASE WHEN addr.address_civic_number_start IS NOT NULL AND addr.address_civic_number_end IS NOT NULL AND addr.address_civic_number_start = addr.address_civic_number_end THEN
                addr.address_civic_number_start
            WHEN addr.address_civic_number_start IS NOT NULL AND addr.address_civic_number_end IS NULL THEN
                addr.address_civic_number_start
            WHEN addr.address_civic_number_start IS NULL AND addr.address_civic_number_end IS NOT NULL THEN
                addr.address_civic_number_end
            END AS civic_number,
            -- Only use civic letters as suffix if they are alphabetic (not numeric)
            CASE
                WHEN addr.address_civic_letter_start IS NOT NULL AND addr.address_civic_letter_start !~ '^[0-9]+$' AND addr.address_civic_letter_end IS NULL THEN
                    addr.address_civic_letter_start
                WHEN addr.address_civic_letter_start IS NULL AND addr.address_civic_letter_end IS NOT NULL AND addr.address_civic_letter_end !~ '^[0-9]+$' THEN
                    addr.address_civic_letter_end
                WHEN addr.address_civic_letter_start IS NOT NULL AND addr.address_civic_letter_start !~ '^[0-9]+$' AND addr.address_civic_letter_end IS NOT NULL AND addr.address_civic_letter_end !~ '^[0-9]+$' THEN
                    CASE 
                        WHEN addr.address_civic_letter_start = addr.address_civic_letter_end THEN addr.address_civic_letter_start
                    END
            END AS civic_number_suffix,
            pr.code_int as municipality_code,
            streets.street_name as property_registry_street_name,
            c.corrected as corrected_street_name,
            c.normalized as normalized_street_name
        FROM ${propertyRegistrySchema}.${propertyRegistryTable} pr
        JOIN ${propertyRegistrySchema}.${addressesTableName} addr ON pr.id_provinc = addr.id_provinc
        LEFT JOIN ${propertyRegistrySchema}.${streetNamesViewName} streets
            ON pr.code_int = streets.municipality_code
            AND pr.id_provinc = ANY(streets.id_provincs)
        LEFT JOIN ${propertyRegistrySchema}.${codeGeneriqueAdresseTableName} cga
            ON addr.code_generique_adresse = cga.code
        LEFT JOIN ${propertyRegistrySchema}.${codeLienAdresseTableName} cla
            ON addr.code_lien_adresse = cla.code
        LEFT JOIN ${propertyRegistrySchema}.${codeOrientationAdresseTableName} coa
            ON addr.code_orientation_adresse = coa.code
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c
            ON pr.code_int = c.municipality_code
            AND c.pr_name = COALESCE(streets.street_name, addr.address_street_name)
        WHERE pr.code_int IS NOT NULL
            AND addr.address_street_name IS NOT NULL
            AND addr.address_street_name != ''
            AND (addr.address_civic_number_start IS NOT NULL OR addr.address_civic_number_end IS NOT NULL)
        ORDER BY
            pr.code_int,
            streets.street_name,
            addr.address_civic_number_start,
            addr.address_app_number;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
