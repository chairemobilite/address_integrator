import { Knex } from 'knex';

if (!process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES) {
    throw new Error('DB_RQRR_TABLE_REPORTED_DIFFERENCES is not set');
}

const tableName = process.env.DB_RQRR_TABLE_REPORTED_DIFFERENCES;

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
 * Add the discriminator kinds of the reported RQRR segments: `missing_discriminator` for a segment of a
 * street in several parts without discriminator, and `qo_discriminator` for a discriminator differing
 * from the Odonymie Québec one (e.g. `Havre-Aubert` and `Île de Havre-Aubert`), the RQRR one to correct;
 * the note gives the discriminator
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await setKinds(knex, [
        'removed',
        'geometry',
        'missing',
        'osm_fix',
        'missing_discriminator',
        'qo_discriminator',
    ]);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex(tableName).whereIn('kind', ['missing_discriminator', 'qo_discriminator']).delete();
    await setKinds(knex, ['removed', 'geometry', 'missing', 'osm_fix']);
};
