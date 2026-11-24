import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

/** Kinds of report before this migration (see `2026_007_addReportedOdonym`) */
const PREVIOUS_KINDS = [
    'removed',
    'geometry',
    'missing',
    'osm_fix',
    'missing_discriminator',
    'qo_discriminator',
    'odonym',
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
 * Add the `other_street` kind of the reported RQRR segments: a segment with the name of another street
 * than its own (e.g. `Rue les Érables` on a segment of `Chemin de l'Île-Roussin`), to correct in the RQRR;
 * the note gives the street name of the segment
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await setKinds(knex, [...PREVIOUS_KINDS, 'other_street']);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex(tableName).where('kind', 'other_street').delete();
    await setKinds(knex, PREVIOUS_KINDS);
};
