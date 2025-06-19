import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}
const prefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX;
if (prefix === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
const tableNamePrefix = prefix ? `${prefix}_` : '';
const codeGeneriqueAdresseTableName = tableNamePrefix + 'code_generique_adresse';
const codeLienAdresseTableName = tableNamePrefix + 'code_lien_adresse';
const codeOrientationAdresseTableName = tableNamePrefix + 'code_orientation_adresse';
const viewName = 'property_registry_street_names_by_municipality_code';

export const up = async function (knex: Knex): Promise<void> {
    // Create the updated view with id_provinc array
    await knex.raw(`
        CREATE VIEW ${viewName} AS
        SELECT
            addr.code_int as municipality_code,
            TRIM(
                REGEXP_REPLACE(
                    CONCAT_WS(' ',
                        REPLACE(cga.descriptio, ''', ''''),
                        REPLACE(cla.descriptio, ''', ''''),
                        REPLACE(addr.address_street_name, ''', ''''),
                        REPLACE(coa.descriptio, ''', '''')
                    ),
                    ''' ',
                    '''',
                    'g'
                )
            ) AS street_name,
            array_agg(DISTINCT addr.id_provinc) AS id_provincs
        FROM ${addressesTableName} addr
        LEFT JOIN ${codeGeneriqueAdresseTableName} cga 
            ON addr.code_generique_adresse = cga.code
        LEFT JOIN ${codeLienAdresseTableName} cla 
            ON addr.code_lien_adresse = cla.code
        LEFT JOIN ${codeOrientationAdresseTableName} coa 
            ON addr.code_orientation_adresse = coa.code
        WHERE addr.code_int IS NOT NULL
          AND addr.address_street_name IS NOT NULL
          AND addr.address_street_name != ''
        GROUP BY addr.code_int, street_name
        ORDER BY addr.code_int, street_name;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${viewName};`);
};
