import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_RQA_TABLE_MOVED_POINTS) {
    throw new Error('DB_RQA_TABLE_MOVED_POINTS is not set');
}

const tableName = process.env.DB_RQA_TABLE_MOVED_POINTS;

/**
 * Points of the RQA addresses placed on their doors, from iD, one row by moved address. The addresses table keeps the
 * points of the RQA as imported.
 *
 * - `identifiant_unique_adresse` has no foreign key to the addresses table: its import truncates it with `CASCADE`,
 *   which would also empty this table.
 * - `id_provinc` (property registry unit), `no_lot` (lot of the cadastre) and `osm_node_id` are what the point was
 *   placed with, to find later where it comes from. `osm_node_id` is null without door in OSM, or when its node was
 *   not sent to OSM yet.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.string('identifiant_unique_adresse').primary();
        table.specificType('geog', 'geography(Point, 4326)').notNullable();
        table.index('geog', undefined, 'GIST');
        table.string('id_provinc').notNullable();
        table.string('no_lot').notNullable();
        table.bigInteger('osm_node_id');
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(tableName));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(tableName);
};
