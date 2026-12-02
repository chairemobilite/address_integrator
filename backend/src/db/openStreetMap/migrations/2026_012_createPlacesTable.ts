import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_OPENSTREETMAP_TABLE_PLACES) {
    throw new Error('DB_OPENSTREETMAP_TABLE_PLACES is not set');
}

const placesTableName = process.env.DB_OPENSTREETMAP_TABLE_PLACES;

/**
 * Named OSM places (islands, lakes, rivers, camps...), to validate the RQRR segments naming a place
 * instead of a street. They are downloaded on demand, within the bounds of the map.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(placesTableName, (table) => {
        table.increments('id').primary();
        // e.g. way/123
        table.string('osm_id').notNullable().unique();
        table.string('element_type').notNullable();
        table.bigInteger('element_id').notNullable();
        table.string('name').notNullable();
        table.string('official_name');
        // First place tag of the element, e.g. place=islet or natural=water
        table.string('kind').notNullable();
        // Polygon of an area, line of a river, point of a node
        table.specificType('geog', 'geography(Geometry, 4326)').notNullable();
        table.index('geog', undefined, 'GIST');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });
    await knex.raw(onUpdateTrigger(placesTableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(placesTableName);
};
