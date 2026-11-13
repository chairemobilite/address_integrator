import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREET_SOURCE_LINKS) {
    throw new Error('DB_COMBINED_TABLE_STREET_SOURCE_LINKS is not set');
}

const sourceLinksTable = process.env.DB_COMBINED_TABLE_STREET_SOURCE_LINKS;

/**
 * Delete the links of the OSM streets of the split streets identified by their id in the OSM streets table (a
 * number), which each download of the OSM streets replaces: an OSM street is identified by its OSM id (`osm_id`,
 * e.g. `way/123`), which a download keeps. The street validation links the OSM streets again (see `source_links`
 * in the backend).
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(
        `DELETE FROM ${sourceLinksTable} WHERE source = 'osm_street' AND source_id ~ '^[0-9]+$'`
    );
};

/**
 * The links are not restored: the street validation computes them again.
 */
export const down = async function (): Promise<void> {};
