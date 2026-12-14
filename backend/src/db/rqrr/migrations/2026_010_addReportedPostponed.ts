import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

/** Kinds of report before this migration (see `2026_009_renameReportedMissingDiscriminator`) */
const PREVIOUS_KINDS = [
    'removed',
    'geometry',
    'missing',
    'osm_fix',
    'qo_discriminator',
    'odonym',
    'other_street',
    'rqrr_missing_discriminator',
];

/**
 * Replace the values accepted by the `kind` check constraint created by `table.enu`
 * @param knex Knex instance
 * @param kinds Accepted values of `kind`
 */
const setKinds = async (knex: Knex, kinds: string[]): Promise<void> => {
    await knex.raw(`ALTER TABLE ?? DROP CONSTRAINT IF EXISTS ??`, [
        tableName,
        `${tableName}_kind_check`,
    ]);
    // DDL cannot have bound values: the kinds are constants of this migration
    await knex.raw(
        `ALTER TABLE ?? ADD CONSTRAINT ?? CHECK (kind IN (${kinds.map((kind) => `'${kind}'`).join(', ')}))`,
        [tableName, `${tableName}_kind_check`]
    );
};

/**
 * Add the `postponed` kind of the reported RQRR segments and OSM streets: a difference to check again later,
 * e.g. a street proposed or under construction that only one source has. Nothing is sent to the ministry.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await setKinds(knex, [...PREVIOUS_KINDS, 'postponed']);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex(tableName).where('kind', 'postponed').delete();
    await setKinds(knex, PREVIOUS_KINDS);
};
