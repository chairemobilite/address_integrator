import { Knex } from 'knex';

if (!process.env.DB_ADRESSES_QUEBEC_SCHEMA) {
    throw new Error('DB_ADRESSES_QUEBEC_SCHEMA is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_UNITS is not set');
}

if (!process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES) {
    throw new Error('DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES is not set');
}

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

const aqSchema = process.env.DB_ADRESSES_QUEBEC_SCHEMA;
const aqAddressesTable = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES;
const aqRoutesTable = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const aqUnitsTable = process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS;
const aqPostalCodesTable = process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES;
const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const combinedStreetsTable = process.env.DB_COMBINED_TABLE_STREETS;

const addressesViewName = 'aq_addresses';

export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.${addressesViewName} AS
        SELECT
            addr.idadr,
            addr.idrte,
            CASE
                WHEN units.nounite::text ~ '^[0-9]+'::text THEN units.idunite
                ELSE NULL::character varying
            END AS idunite,
            c.id AS combined_id,
            c.uuid AS combined_uuid,
            CAST(
                CASE
                    WHEN units.nounite::text ~ '^[0-9]+'::text THEN substring(units.nounite::text, '^([0-9]+)'::text)
                    WHEN addr.nocivqsuf ~ '^[0-9]+$'::text THEN addr.nocivqsuf
                    ELSE NULL
                END AS INTEGER
            ) AS unit_number,
            addr.nocivq AS civic_number,
            CASE
                WHEN addr.nocivqsuf IS NOT NULL AND addr.nocivqsuf !~ '^[0-9]+$'::text THEN addr.nocivqsuf
                WHEN units.nounite::text ~ '^[0-9]+[A-Za-z]'::text THEN substring(units.nounite::text, '^[0-9]+([A-Za-z]+)'::text)
                WHEN units.nounite::text ~ '^[A-Za-z]'::text THEN units.nounite::text
                ELSE NULL::text
            END AS civic_number_suffix,
            routes.code_int_left AS street_municipality_code_left,
            routes.code_int_right AS street_municipality_code_right,
            addr.codemun::integer AS address_municipality_code,
            c.municipality_code AS combined_municipality_code,
            CASE
                WHEN addr.coterte::text = 'G'::text THEN routes.street_name_left
                WHEN addr.coterte::text = 'D'::text THEN routes.street_name_right
                ELSE COALESCE(routes.street_name_left, routes.street_name_right)
            END AS street_name,
            CASE
                WHEN routes.street_name_left::text <> routes.street_name_right::text THEN false
                ELSE true
            END AS is_street_name_same_on_both_sides,
            CASE
                WHEN addr.coterte::text = 'G'::text THEN routes.code_int_left
                WHEN addr.coterte::text = 'D'::text THEN routes.code_int_right
                ELSE COALESCE(routes.code_int_left, routes.code_int_right)
            END AS street_municipality_code,
            postal_codes_addresses.codpos AS address_postal_code,
            postal_codes_units.codpos AS unit_postal_code,
            c.corrected AS corrected_street_name,
            c.normalized AS normalized_street_name
        FROM ${aqSchema}.${aqAddressesTable} addr
        LEFT JOIN ${aqSchema}.${aqPostalCodesTable} postal_codes_addresses ON addr.idadr::text = postal_codes_addresses.idadr::text
        LEFT JOIN ${aqSchema}.${aqUnitsTable} units ON addr.idadr::text = units.idadr::text
        LEFT JOIN ${aqSchema}.${aqPostalCodesTable} postal_codes_units ON units.idunite::text = postal_codes_units.idunite::text
        JOIN ${aqSchema}.${aqRoutesTable} routes ON addr.idrte::text = routes.idrte::text
        LEFT JOIN ${combinedSchema}.${combinedStreetsTable} c ON c.municipality_code = addr.codemun::integer AND c.aq_name::text =
            CASE
                WHEN addr.coterte::text = 'G'::text THEN routes.street_name_left
                WHEN addr.coterte::text = 'D'::text THEN routes.street_name_right
                ELSE NULL::character varying
        END::text
        WHERE addr.nocivq IS NOT NULL
        ORDER BY 
            (addr.codemun::integer),
            (
                CASE
                    WHEN addr.coterte::text = 'G'::text THEN routes.street_name_left
                    WHEN addr.coterte::text = 'D'::text THEN routes.street_name_right
                ELSE COALESCE(routes.street_name_left, routes.street_name_right)
                END
            ),
            addr.nocivq,
            units.nounite;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.${addressesViewName};`);
};
