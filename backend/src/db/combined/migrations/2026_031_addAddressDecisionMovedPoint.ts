import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * `moved_geog`: point of a RQA address moved by hand on its door in the address validation. The points of the
 * property registry units are placed on the doors, not those of the RQA: a RQA address without property registry
 * address, or with a civic suffix on its own RQA point, is combined on its moved point, which is also the one
 * of its node to add in OSM (see `address_decisions` in the backend). A moved address can have neither action nor
 * report.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            ADD COLUMN moved_geog geography(Point, 4326),
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check
                CHECK (action IS NOT NULL OR report OR report_mamh OR moved_geog IS NOT NULL)
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(
        `DELETE FROM ${decisionsTable} WHERE action IS NULL AND NOT report AND NOT report_mamh`
    );
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_check,
            ADD CONSTRAINT ${decisionsTable}_check CHECK (action IS NOT NULL OR report OR report_mamh),
            DROP COLUMN moved_geog
    `);
};
