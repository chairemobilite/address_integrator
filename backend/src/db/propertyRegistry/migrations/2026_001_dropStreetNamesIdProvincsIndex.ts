import { Knex } from 'knex';

const viewName = 'pr_street_names_by_municipality_code';

/**
 * The queries join the units of a street name with `id_provinc = ANY(id_provincs)`, which a GIN
 * index cannot serve (only `@>` or `&&` can): the GIN index of id_provincs is dropped.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP INDEX IF EXISTS idx_${viewName}_id_provincs`);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(
        `CREATE INDEX IF NOT EXISTS idx_${viewName}_id_provincs ON ${viewName} USING GIN (id_provincs)`
    );
};
