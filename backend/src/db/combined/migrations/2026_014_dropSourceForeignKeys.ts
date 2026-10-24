import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const addressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;

// [table, column] pairs referencing source tables (knex names their constraint `${table}_${column}_foreign`)
const sourceLinks: [string, string][] = [
    [streetsTable, 'dgeq_odonym_no_sequence'],
    [addressesTable, 'dgeq_no_sequence'],
    [addressesTable, 'rqa_id'],
    [addressesTable, 'stat_can_oda_id'],
    [addressesTable, 'stat_can_oda_original_id'],
    [`${addressesTable}_pr_ids`, 'pr_address_id'],
    [`${addressesTable}_pr_id_provincs`, 'pr_id_provinc'],
    [`${addressesTable}_osm_int_ids`, 'osm_internal_id'],
];

/**
 * Source tables are replaced at each import (truncate, schema swap or new yearly schema), so foreign keys
 * from combined tables to them either delete validated links (ON DELETE CASCADE / SET NULL) or follow the
 * replaced schema. Source links are kept as plain identifiers instead.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    for (const [table, column] of sourceLinks) {
        await knex.raw(`ALTER TABLE ${table} DROP CONSTRAINT IF EXISTS ${table}_${column}_foreign`);
    }
};

/**
 * Foreign keys are not restored: identifiers may no longer exist in the current source tables.
 */
export const down = async function (): Promise<void> {};
