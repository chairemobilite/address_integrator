import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_IGNORED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_IGNORED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_IGNORED_DIFFERENCES;

/**
 * RQRR road segments and OSM streets whose difference with the other source is accepted, e.g. a RQRR
 * segment going on past the end of the OSM street on a service track not worth naming in OSM, or the
 * second carriageway of an OSM street absent from RQRR. Such a segment or street no longer differs
 * from the other source and the street ends lying on it are no longer endpoint gaps.
 *
 * `source_id` is the stable id of the source, since the table ids change with each import: the RQRR
 * `identifiant_unique_reseau_routier` or the OSM `osm_id`. `geometry_md5` is the md5 of the geometry
 * (`md5(ST_AsBinary(ST_SnapToGrid(geog::geometry, 0.000001)))`): a segment or street whose geometry
 * changed is no longer ignored and must be reviewed again.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.enu('source', ['rqrr', 'osm']).notNullable();
        table.string('source_id').notNullable();
        table.primary(['source', 'source_id']);
        table.string('geometry_md5').notNullable();
        table.integer('municipality_code').notNullable().index();
        table.text('reason');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    return knex.schema.dropTable(tableName);
};
