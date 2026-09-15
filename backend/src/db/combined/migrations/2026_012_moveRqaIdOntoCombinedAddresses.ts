import { Knex } from 'knex';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const addressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;
const rqaSchema = process.env.DB_RQA_SCHEMA;
const rqaAddressesTable = process.env.DB_RQA_TABLE_ADDRESSES;
const rqaIdsJoinTable = `${addressesTable}_rqa_ids`;

/**
 * RQA identifiers are unique. Store the FK on combined_addresses instead of
 * the many-to-many join table.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    if (!(await knex.schema.hasColumn(addressesTable, 'rqa_id'))) {
        await knex.schema.alterTable(addressesTable, (table) => {
            table
                .string('rqa_id')
                .nullable()
                .references('identifiant_unique_adresse')
                .inTable(`${rqaSchema}.${rqaAddressesTable}`)
                .onDelete('SET NULL');
            table.unique(['rqa_id']);
            table.index('rqa_id');
        });
    }

    if (await knex.schema.hasTable(rqaIdsJoinTable)) {
        await knex.raw(`
            UPDATE ${combinedSchema}.${addressesTable} ca
            SET rqa_id = src.rqa_id
            FROM (
                SELECT DISTINCT ON (combined_address_id) combined_address_id, rqa_id
                FROM ${combinedSchema}.${rqaIdsJoinTable}
                ORDER BY combined_address_id, rqa_id
            ) src
            WHERE ca.id = src.combined_address_id
              AND ca.rqa_id IS NULL
        `);
        await knex.schema.dropTable(rqaIdsJoinTable);
    }
};

/**
 * Recreate the join table and move rqa_id values back.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    if (!(await knex.schema.hasTable(rqaIdsJoinTable))) {
        await knex.schema.createTable(rqaIdsJoinTable, (table) => {
            table.increments('id').primary();
            table
                .integer('combined_address_id')
                .notNullable()
                .references('id')
                .inTable(`${combinedSchema}.${addressesTable}`)
                .onDelete('CASCADE');
            table
                .string('rqa_id')
                .notNullable()
                .references('identifiant_unique_adresse')
                .inTable(`${rqaSchema}.${rqaAddressesTable}`)
                .onDelete('CASCADE');
            table.unique(['combined_address_id', 'rqa_id']);
            table.index('combined_address_id');
            table.index('rqa_id');
        });
    }

    if (await knex.schema.hasColumn(addressesTable, 'rqa_id')) {
        await knex.raw(`
            INSERT INTO ${combinedSchema}.${rqaIdsJoinTable} (combined_address_id, rqa_id)
            SELECT id, rqa_id
            FROM ${combinedSchema}.${addressesTable}
            WHERE rqa_id IS NOT NULL
            ON CONFLICT (combined_address_id, rqa_id) DO NOTHING
        `);
        await knex.schema.alterTable(addressesTable, (table) => {
            table.dropColumn('rqa_id');
        });
    }
};
