import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

/** Kinds of report before this migration (see `2026_006_addReportedMissingDiscriminator`) */
const PREVIOUS_KINDS = [
    'removed',
    'geometry',
    'missing',
    'osm_fix',
    'missing_discriminator',
    'qo_discriminator',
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
 * Add the `odonym` kind of the reported RQRR segments: a segment whose odonym is not a standard street
 * name or is wrong (e.g. `Le 47` for `Route Transanticostienne`), to correct in the RQRR; the note gives
 * the expected odonym
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await setKinds(knex, [...PREVIOUS_KINDS, 'odonym']);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex(tableName).where('kind', 'odonym').delete();
    await setKinds(knex, PREVIOUS_KINDS);
};
