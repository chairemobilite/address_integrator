import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_PROPERTY_REGISTRY_SCHEMA) {
    throw new Error('DB_PROPERTY_REGISTRY_SCHEMA is not set');
}

if (!process.env.DB_PROPERTY_REGISTRY_TABLE) {
    throw new Error('DB_PROPERTY_REGISTRY_TABLE is not set');
}

const combinedAddressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;
const prIdProvincsJoinTable = `${combinedAddressesTable}_pr_id_provincs`;
const propertyRegistryTable = `${process.env.DB_PROPERTY_REGISTRY_SCHEMA}.${process.env.DB_PROPERTY_REGISTRY_TABLE}`;

/**
 * Whether the point (geog) of a combined address is on the building entrance, so that the addresses
 * to export are selected without a join. The saved addresses have the point of their property
 * registry unit: the existing rows get the entrance alignment of their unit
 * (geog_changed_entrance_aligned). NULL when unknown.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(combinedAddressesTable, (table) => {
        table.boolean('geog_entrance_aligned');
    });
    await knex.raw(`
        UPDATE ${combinedAddressesTable} a
        SET geog_entrance_aligned = units.aligned
        FROM (
            SELECT j.combined_address_id, bool_or(pr.geog_changed_entrance_aligned) AS aligned
            FROM ${prIdProvincsJoinTable} j
            JOIN ${propertyRegistryTable} pr ON pr.id_provinc = j.pr_id_provinc
            GROUP BY j.combined_address_id
        ) units
        WHERE units.combined_address_id = a.id
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(combinedAddressesTable, (table) => {
        table.dropColumn('geog_entrance_aligned');
    });
};
