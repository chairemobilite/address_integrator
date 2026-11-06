import { Knex } from 'knex';

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

const addressesTableName = process.env.DB_RQA_TABLE_ADDRESSES;
const rqaSchema = process.env.DB_RQA_SCHEMA;

/**
 * The RQA has "Inconnu" instead of a matricule_unite_evaluation for the addresses whose assessment
 * unit is unknown: the RQA import stores it as NULL (UNKNOWN_ASSESSMENT_UNIT in import_rqa.rs), as
 * do the addresses already imported.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        UPDATE "${rqaSchema}"."${addressesTableName}"
        SET matricule_unite_evaluation = NULL
        WHERE matricule_unite_evaluation = 'Inconnu'
    `);
};

/**
 * Nothing to undo: the unknown assessment units cannot be told apart from the addresses without
 * matricule, and the next RQA import stores them as NULL anyway.
 */
export const down = async function (): Promise<void> {};
