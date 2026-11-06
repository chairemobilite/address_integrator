import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_OPENSTREETMAP_TABLE_BUILDINGS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_BUILDINGS is not set');
}

const buildingsTableName = process.env.DB_OPENSTREETMAP_TABLE_BUILDINGS;

/**
 * OSM buildings, to tell where an address goes: an address point within a building having an entrance
 * is placed on the entrance (in the iD editor), otherwise it is added as a node.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(buildingsTableName, (table) => {
        table.increments('id').primary();
        // e.g. way/123
        table.string('osm_id').notNullable().unique();
        table.string('element_type').notNullable();
        table.bigInteger('element_id').notNullable();
        table.integer('municipality_code').index();
        // Value of the `building` tag, e.g. house or yes
        table.string('building');
        // Nodes of the outline tagged `entrance` or `routing:entrance`
        table.integer('entrance_count').notNullable().defaultTo(0);
        table.specificType('geog', 'geography(MultiPolygon, 4326)');
        table.index('geog', undefined, 'GIST');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });
    await knex.raw(onUpdateTrigger(buildingsTableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(buildingsTableName);
};
