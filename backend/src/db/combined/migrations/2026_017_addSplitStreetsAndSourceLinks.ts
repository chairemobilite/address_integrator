import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREET_SOURCE_LINKS) {
    throw new Error('DB_COMBINED_TABLE_STREET_SOURCE_LINKS is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const sourceLinksTable = process.env.DB_COMBINED_TABLE_STREET_SOURCE_LINKS;

/**
 * Streets split into sections with distinct discriminators:
 * - `proposed_rqrr_discriminator`: the discriminator was entered by hand because the RQRR name has none
 *   (sections more than 100 m apart), and must be proposed to the RQRR.
 * - `proposed_qo_discriminator`: Odonymie Québec has the name without this discriminator, linked to each
 *   section, so the discriminator must also be proposed to Odonymie Québec.
 * - `rqrr_segment_ids`: `identifiant_unique_reseau_routier` of the RQRR road segments of the section (stable
 *   across imports), needed when the RQRR name has no discriminator.
 * - Source links table: the property registry, the OSM addresses and the OSM streets without `official_name`
 *   have no discriminator, so each PR feature (`id_provinc`), OSM address (`id`) or OSM street (`id`) of a
 *   split street is linked to the section with the nearest geometry (`auto`) or by hand (`manual`).
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.alterTable(streetsTable, (table) => {
        table.boolean('proposed_rqrr_discriminator').notNullable().defaultTo(false);
        table.boolean('proposed_qo_discriminator').notNullable().defaultTo(false);
        table.specificType('rqrr_segment_ids', 'text[]');
    });
    await knex.schema.createTable(sourceLinksTable, (table) => {
        table.enu('source', ['pr', 'osm', 'osm_street']).notNullable();
        // id_provinc for the property registry, id of the OSM address or OSM street
        table.string('source_id').notNullable();
        // A PR feature can have addresses on several streets (e.g. corner lot): one link per street name
        table.string('source_street_name').notNullable();
        table.primary(['source', 'source_id', 'source_street_name']);
        table
            .integer('combined_street_id')
            .notNullable()
            .references('id')
            .inTable(streetsTable)
            .onDelete('CASCADE');
        table.float('distance_m');
        table.enu('method', ['auto', 'manual']).notNullable();
        table.timestamps(true, true);
        table.index('combined_street_id');
    });
    await knex.raw(onUpdateTrigger(sourceLinksTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(sourceLinksTable);
    await knex.schema.alterTable(streetsTable, (table) => {
        table.dropColumn('proposed_rqrr_discriminator');
        table.dropColumn('proposed_qo_discriminator');
        table.dropColumn('rqrr_segment_ids');
    });
};
