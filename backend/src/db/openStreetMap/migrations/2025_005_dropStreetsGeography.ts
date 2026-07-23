import { Knex } from 'knex';

if (!process.env.DB_OPENSTREETMAP_TABLE_STREETS) {
    throw new Error('DB_OPENSTREETMAP_TABLE_STREETS is not set');
}

const streetsTableName = process.env.DB_OPENSTREETMAP_TABLE_STREETS;

/**
 * Street geometry is not used anywhere in the street name validation pipeline (see
 * AUDIT_TODO.md section 1.1): the only query that ever read it back was exercised solely by an
 * integration test, never by production code. OpenStreetMap remains the source of truth and can
 * be re-fetched live via Overpass if a spatial need ever comes up, so we stop persisting it.
 * OSM *addresses* keep their `geog` (Point) column untouched.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.dropIndex('geog');
        table.dropColumn('geog');
    });
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTableName, (table) => {
        table.specificType('geog', 'geography(LineString, 4326)');
        table.index('geog', undefined, 'GIST');
    });
};
