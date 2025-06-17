import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}
if (process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
const tableNamePrefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX + '_';
const codeGeneriqueAdresseTableName = tableNamePrefix + 'code_generique_adresse';
const codeLienAdresseTableName = tableNamePrefix + 'code_lien_adresse';
const codeOrientationAdresseTableName = tableNamePrefix + 'code_orientation_adresse';
const viewName = 'property_registry_street_names_by_municipality_code';

export const up = async function (knex: Knex): Promise<void> {
    // Create the view for unique street names by municipality code
    await knex.raw(`
        CREATE VIEW ${viewName} AS
        SELECT DISTINCT
            addr.code_mun AS municipality_code,
            TRIM(
                REGEXP_REPLACE(
                    CONCAT_WS(' ',
                        REPLACE(cga.descriptio, '’', ''''),
                        REPLACE(cla.descriptio, '’', ''''),
                        REPLACE(addr.address_street_name, '’', ''''),
                        REPLACE(coa.descriptio, '’', '''')
                    ),
                    ''' ',
                    '''',
                    'g'
                )
            ) AS street_name
        FROM ${addressesTableName} addr
        LEFT JOIN ${codeGeneriqueAdresseTableName} cga 
            ON addr.code_generique_adresse = cga.code
        LEFT JOIN ${codeLienAdresseTableName} cla 
            ON addr.code_lien_adresse = cla.code
        LEFT JOIN ${codeOrientationAdresseTableName} coa 
            ON addr.code_orientation_adresse = coa.code
        WHERE addr.code_mun IS NOT NULL
          AND addr.address_street_name IS NOT NULL
          AND addr.address_street_name != ''
        ORDER BY addr.code_mun, street_name;
    `);

    // Create index on the view for better performance
    await knex.raw(`
        CREATE INDEX idx_${viewName}_municipality_code 
        ON ${addressesTableName} (code_mun) 
        WHERE code_mun IS NOT NULL 
          AND address_street_name IS NOT NULL 
          AND address_street_name != '';
    `);

    await knex.raw(`
        CREATE INDEX idx_${viewName}_street_name 
        ON ${addressesTableName} (address_street_name) 
        WHERE address_street_name IS NOT NULL 
          AND address_street_name != '';
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop the indexes
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_municipality_code;`);
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_street_name;`);

    // Drop the view
    await knex.raw(`DROP VIEW IF EXISTS ${viewName};`);
};
