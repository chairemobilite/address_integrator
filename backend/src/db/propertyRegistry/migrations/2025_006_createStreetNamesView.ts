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
const viewName = 'pr_street_names_by_municipality_code';

export const up = async function (knex: Knex): Promise<void> {
    // Create the updated materialized view with id_provinc array
    await knex.raw(`
        CREATE MATERIALIZED VIEW ${viewName} AS
        SELECT
            addr.code_int as municipality_code,
            TRIM(
            REPLACE(
                REPLACE(
                    CONCAT_WS(' ',
                        cga.descriptio,
                        cla.descriptio,
                        addr.address_street_name,
                        coa.descriptio
                    ),
                    '’',
                    ''''),
                    ''' ',
                    ''''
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

    // Create indexes on the materialized view for better query performance
    await knex.raw(`
        CREATE INDEX idx_${viewName}_municipality_code 
        ON ${viewName} (municipality_code);
    `);

    await knex.raw(`
        CREATE INDEX idx_${viewName}_street_name 
        ON ${viewName} (street_name);
    `);

    // Create GIN index on id_provincs array for fast array queries
    await knex.raw(`
        CREATE INDEX idx_${viewName}_id_provincs 
        ON ${viewName} USING GIN (id_provincs);
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop the materialized view indexes
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_municipality_code;`);
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_street_name;`);
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_id_provincs;`);

    // Drop the materialized view
    await knex.raw(`DROP MATERIALIZED VIEW IF EXISTS ${viewName};`);
};
