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
 * Whether the point (geog) of a combined address is only approximate, as the one of its property registry unit
 * (geog_approximate), with the largest distance to the right point in metres, NULL when unknown. The existing rows get
 * the values of their units at the same point.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(combinedAddressesTable, (table) => {
        table.boolean('geog_approximate');
        table.integer('geog_approximate_max_error_distance_m');
    });
    await knex.raw(`
        UPDATE ${combinedAddressesTable} a
        SET geog_approximate = units.approximate, geog_approximate_max_error_distance_m = units.max_error_m
        FROM (
            SELECT j.combined_address_id, pr.geog::geometry AS point, bool_or(pr.geog_approximate) AS approximate,
                max(pr.geog_approximate_max_error_distance_m) FILTER (WHERE pr.geog_approximate) AS max_error_m
            FROM ${prIdProvincsJoinTable} j
            JOIN ${propertyRegistryTable} pr ON pr.id_provinc = j.pr_id_provinc
            GROUP BY j.combined_address_id, pr.geog::geometry
        ) units
        WHERE units.combined_address_id = a.id AND ST_Equals(units.point, a.geog::geometry)
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(combinedAddressesTable, (table) => {
        table.dropColumn('geog_approximate');
        table.dropColumn('geog_approximate_max_error_distance_m');
    });
};
