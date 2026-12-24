import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_OPENSTREETMAP_TABLE_ADDRESS_INTERPOLATIONS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_ADDRESS_INTERPOLATIONS is not set');
}

const interpolationsTableName = process.env.DB_OPENSTREETMAP_TABLE_ADDRESS_INTERPOLATIONS;

/**
 * OSM address interpolation lines (ways tagged `addr:interpolation`): a line stands for the civic numbers between
 * those of its nodes, without their real position. Its nodes are not the points of their addresses, and the line is
 * to delete from OSM once each address of its range has its own point.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(interpolationsTableName, (table) => {
        table.increments('id').primary();
        // e.g. way/123
        table.string('osm_id').notNullable().unique();
        table.bigInteger('element_id').notNullable();
        table.integer('municipality_code').index();
        // Value of the `addr:interpolation` tag, e.g. odd, even or all
        table.string('interpolation').notNullable();
        // Ids of the OSM nodes of the line, in its order
        table.specificType('node_ids', 'bigint[]').notNullable();
        // `addr:housenumber` of each node of the line, in the order of `node_ids`, null for a node without one
        table.specificType('housenumbers', 'text[]').notNullable();
        // `addr:street` of the first node of the line having one
        table.string('street');
        table.specificType('geog', 'geography(LineString, 4326)');
        table.index('geog', undefined, 'GIST');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });
    await knex.raw(onUpdateTrigger(interpolationsTableName));
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(interpolationsTableName);
};
