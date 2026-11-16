import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `forced_osm_id`: OSM address (e.g. `node/123`) of a combined address accepted as it is by hand in the address
 * validation, whatever its differences with the combined address (point, address tags, section of the street),
 * e.g. an `addr:city` checked by hand for an address without RQA postal code. `forced_osm_version` is the
 * fingerprint of the OSM address when it was accepted (see `decision_versions` in the backend): once the OSM
 * address changes, it is compared with the combined address again. Kept with the action and the reports of the
 * decision, which can have neither.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN forced_osm_id text,
            ADD COLUMN forced_osm_version text,
            ADD CONSTRAINT ${decisionsTable}_forced_osm_check
                CHECK ((forced_osm_id IS NULL) = (forced_osm_version IS NULL)),
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report OR report_mamh
                OR moved_geog IS NOT NULL OR forced_osm_id IS NOT NULL)
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        DELETE FROM ${decisionsTable}
        WHERE action IS NULL AND NOT report AND NOT report_mamh AND moved_geog IS NULL
    `);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check
                CHECK (action IS NOT NULL OR report OR report_mamh OR moved_geog IS NOT NULL),
            DROP CONSTRAINT ${decisionsTable}_forced_osm_check,
            DROP COLUMN forced_osm_id,
            DROP COLUMN forced_osm_version
    `);
};
