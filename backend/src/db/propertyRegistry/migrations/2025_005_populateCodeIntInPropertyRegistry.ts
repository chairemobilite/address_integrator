import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE is not set');
}
if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

const tableName = process.env.DB_PROPERTY_REGISTRY_TABLE;
const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;

export const up = async function (knex: Knex): Promise<void> {
    // Update the main property registry table
    await knex.raw(`
        UPDATE ${tableName}
        SET code_int = CASE
            WHEN code_mun ~ '^[0-9]+$' THEN CAST(code_mun AS INTEGER)
            ELSE NULL
        END;
    `);

    // Update the addresses table
    await knex.raw(`
        UPDATE ${addressesTableName}
        SET code_int = CASE
            WHEN code_mun ~ '^[0-9]+$' THEN CAST(code_mun AS INTEGER)
            ELSE NULL
        END;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Revert the changes by setting code_int to null
    await knex.raw(`
        UPDATE ${tableName}
        SET code_int = NULL;
    `);

    await knex.raw(`
        UPDATE ${addressesTableName}
        SET code_int = NULL;
    `);
};
