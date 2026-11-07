import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}
if (!process.env.DB_RQA_SCHEMA || !process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_SCHEMA and DB_RQA_TABLE_ADDRESSES must be set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;
const rqaTable = `"${process.env.DB_RQA_SCHEMA}"."${process.env.DB_RQA_TABLE_ADDRESSES}"`;

/**
 * Version of the source address at the time of the decision (see `decision_versions` in the backend): a postponed
 * address whose source changed since is to validate again. The decisions on the current RQA addresses get the
 * version of their address; the others have none: a postponed property registry address is to validate again.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`ALTER TABLE ${decisionsTable} ADD COLUMN source_version text`);
    await knex.raw(`
        UPDATE ${decisionsTable} d
        SET source_version = COALESCE(extract(epoch FROM r.date_modification)::bigint, 0)::text
        FROM ${rqaTable} r
        WHERE d.source = 'rqa' AND r.identifiant_unique_adresse = d.source_id AND r.date_fin IS NULL
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`ALTER TABLE ${decisionsTable} DROP COLUMN source_version`);
};
