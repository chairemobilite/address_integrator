import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

/** Kinds of report other than the renamed one (see `2026_008_addReportedOtherStreet`) */
const OTHER_KINDS = [
    'removed',
    'geometry',
    'missing',
    'osm_fix',
    'qo_discriminator',
    'odonym',
    'other_street',
];
const PREVIOUS_KIND = 'missing_discriminator';
const KIND = 'rqrr_missing_discriminator';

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
 * Replace the kind of the reports by another one, both being accepted meanwhile
 * @param knex Knex instance
 * @param from Kind of the reports to change
 * @param to Kind they get, the only one of the two accepted afterwards
 */
const renameKind = async (knex: Knex, from: string, to: string): Promise<void> => {
    await setKinds(knex, [...OTHER_KINDS, from, to]);
    await knex(tableName).where('kind', from).update({ kind: to });
    await setKinds(knex, [...OTHER_KINDS, to]);
};

/**
 * Rename the `missing_discriminator` kind of the reported RQRR segments to `rqrr_missing_discriminator`: the
 * discriminator is missing from the RQRR, unlike the one an OSM street lacks (`osm_missing_discriminator`
 * difference) or the one Odonymie Québec lacks (`missing_discriminator` kind of its own reports)
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await renameKind(knex, PREVIOUS_KIND, KIND);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await renameKind(knex, KIND, PREVIOUS_KIND);
};
