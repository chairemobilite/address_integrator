import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

/**
 * Corrections to make in a source, reported from the map: the RQRR corrections are sent to the ministry
 * (exported as GeoJSON), e.g. a segment of a street that no longer exists, eroded by the shore, or a
 * street missing from the RQRR; the OSM corrections are kept to share the OSM edits between people or
 * over time. Unlike the ignored differences, which accept a difference with the other source, these are
 * errors. A reported RQRR segment or OSM street no longer differs from the other source, until corrected.
 *
 * `kind`: for a RQRR segment (`source` `rqrr`), `removed` when it no longer exists, `geometry` when it is
 * partly gone or misplaced; for an OSM street (`source` `osm`), `missing` when the RQRR has no segment for
 * it (the OSM geometry giving the segment to add), `osm_fix` when it is to correct in OSM (not sent to the
 * ministry). `note` details the correction or who makes it. `source_id` is the stable id of the source, as
 * in the ignored differences: the RQRR `identifiant_unique_reseau_routier` or the OSM `osm_id`;
 * `geometry_md5` the md5 of its geometry: a segment or street whose geometry changed is no longer
 * reported and must be reviewed again. `reported_at` is set once the report is sent to the ministry.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.enu('source', ['rqrr', 'osm']).notNullable();
        table.string('source_id').notNullable();
        table.primary(['source', 'source_id']);
        table.string('geometry_md5').notNullable();
        table.integer('municipality_code').notNullable().index();
        table.enu('kind', ['removed', 'geometry', 'missing', 'osm_fix']).notNullable();
        table.text('note');
        table.timestamp('reported_at');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    return knex.schema.dropTable(tableName);
};
