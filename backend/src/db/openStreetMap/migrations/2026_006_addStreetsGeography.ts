import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * Store the street geometry again: the geographic validation matches the OSM ways with the RQRR
 * road segments, finds the missing or wrongly split ways and checks their splits at the municipal
 * boundaries (see Methodology-StreetNames.md).
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.specificType('geog', 'geography(LineString, 4326)');
        table.index('geog', undefined, 'GIST');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropIndex('geog');
        table.dropColumn('geog');
    });
};
