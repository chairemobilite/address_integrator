import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (
    !process.env.DB_COMBINED_TABLE_IGNORED_ADDRESSES ||
    !process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS ||
    !process.env.DB_COMBINED_TABLE_STREETS
) {
    throw new Error(
        'DB_COMBINED_TABLE_IGNORED_ADDRESSES, DB_COMBINED_TABLE_ADDRESS_DECISIONS and DB_COMBINED_TABLE_STREETS must be set'
    );
}
if (!process.env.DB_RQA_SCHEMA || !process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_SCHEMA and DB_RQA_TABLE_ADDRESSES must be set');
}

const ignoredTable = process.env.DB_COMBINED_TABLE_IGNORED_ADDRESSES;
const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;
const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const rqaTable = `"${process.env.DB_RQA_SCHEMA}"."${process.env.DB_RQA_TABLE_ADDRESSES}"`;

/** Actions of the decisions table other than `ignore` */
const OTHER_ACTIONS = `'postpone', 'unit', 'suffix', 'accept_osm', 'keep', 'accept_rqa', 'accept_without_pr',
                 'accept_out_of_sequence'`;

/**
 * Current RQA addresses `r` with their street name in the address validation (`street_name`): their recomposed
 * odonym, followed by the discriminator of their proposed section (same as `rqa_section_name_sql` in the backend)
 */
const rqaSectionNames = `
    SELECT r.identifiant_unique_adresse, r.municipality_code, r.numero_municipal,
        r.odonyme_recompose_normal || COALESCE(' (' || section.discriminator || ')', '') AS street_name
    FROM ${rqaTable} r
    LEFT JOIN LATERAL (
        SELECT c.discriminator FROM ${streetsTable} c
        WHERE c.municipality_code = r.municipality_code AND c.proposed_rqrr_discriminator
            AND r.identifiant_reseau_routier = ANY(c.rqrr_segment_ids)
            AND COALESCE(r.discriminant_odonyme, '') = ''
        ORDER BY c.discriminator LIMIT 1
    ) section ON true
    WHERE r.date_fin IS NULL`;

/**
 * Addresses ignored by hand in the address validation (see `matched_addresses/ignored.rs` in the backend). An
 * ignored address is a civic number on a street of a municipality, whatever the source it was ignored on: all its
 * source addresses (with any civic suffix or unit) are ignored. `street_name` is the street name in the address
 * validation: the RQA one with the discriminator of its section, else the property registry one. `source_versions`
 * holds a fingerprint of its addresses in each source (`pr`, `rqa`, `dgeq`, `osm`; a source without address has
 * none): once one differs, the address is to validate again. It is null for an address ignored before the
 * fingerprints, which takes its current ones when first read.
 *
 * The `ignore` decisions of the decisions table, on a single source address, become ignored addresses, and the
 * action is no longer accepted there.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(ignoredTable, (table) => {
        table.integer('municipality_code').notNullable();
        table.string('street_name').notNullable();
        table.integer('civic_number').notNullable();
        table.primary(['municipality_code', 'street_name', 'civic_number']);
        table.text('reason');
        table.jsonb('source_versions');
        table.timestamps(true, true);
    });
    await knex.raw(onUpdateTrigger(ignoredTable));
    await knex.raw(`
        INSERT INTO ${ignoredTable} (municipality_code, street_name, civic_number, reason)
        SELECT d.municipality_code, COALESCE(r.street_name, d.source_street_name), d.civic_number, max(d.reason)
        FROM ${decisionsTable} d
        LEFT JOIN (${rqaSectionNames}) r ON d.source = 'rqa' AND r.identifiant_unique_adresse = d.source_id
        WHERE d.action = 'ignore'
        GROUP BY 1, 2, 3
    `);
    // A report or a moved point is kept without the action
    await knex.raw(`
        DELETE FROM ${decisionsTable}
        WHERE action = 'ignore' AND NOT report AND NOT report_mamh AND moved_geog IS NULL
    `);
    await knex.raw(`UPDATE ${decisionsTable} SET action = NULL WHERE action = 'ignore'`);
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN (${OTHER_ACTIONS}))
    `);
};

/**
 * The ignored addresses become `ignore` decisions again on their current RQA addresses without another action;
 * those without RQA address are lost, the decisions table having no ignored address without source id.
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        ALTER TABLE ${decisionsTable}
            DROP CONSTRAINT ${decisionsTable}_action_check,
            ADD CONSTRAINT ${decisionsTable}_action_check CHECK (action IN ('ignore', ${OTHER_ACTIONS}))
    `);
    await knex.raw(`
        INSERT INTO ${decisionsTable} AS d
            (source, source_id, civic_number, source_street_name, municipality_code, action, reason)
        SELECT 'rqa', r.identifiant_unique_adresse, r.numero_municipal, a.odonyme_recompose_normal,
            r.municipality_code, 'ignore', i.reason
        FROM ${ignoredTable} i
        JOIN (${rqaSectionNames}) r ON r.municipality_code = i.municipality_code
            AND r.street_name = i.street_name AND r.numero_municipal = i.civic_number
        JOIN ${rqaTable} a ON a.identifiant_unique_adresse = r.identifiant_unique_adresse
        ON CONFLICT (source, source_id, civic_number, source_street_name) DO UPDATE
        SET action = 'ignore', reason = COALESCE(d.reason, EXCLUDED.reason) WHERE d.action IS NULL
    `);
    await knex.schema.dropTable(ignoredTable);
};
