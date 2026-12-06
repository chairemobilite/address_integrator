import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `forced_osm_reason`: optional reason of the OSM address accepted as it is (`forced_osm_id`), kept with it apart
 * from the action of the decision; `reason` stays the one of the action, replaced or removed with it. The reason of
 * the decisions without action whose OSM address is accepted as it is, which was the one of this acceptance, is
 * moved to it.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`ALTER TABLE ${decisionsTable} ADD COLUMN forced_osm_reason text`);
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET forced_osm_reason = reason, reason = NULL
        WHERE reason IS NOT NULL AND forced_osm_id IS NOT NULL AND action IS NULL
    `);
};

/**
 * The reason of an OSM address accepted as it is goes back to the reason of a decision without one.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        UPDATE ${decisionsTable}
        SET reason = forced_osm_reason
        WHERE reason IS NULL
    `);
    await knex.raw(`ALTER TABLE ${decisionsTable} DROP COLUMN forced_osm_reason`);
};
