import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS) {
    throw new Error('DB_COMBINED_TABLE_ADDRESS_DECISIONS is not set');
}

const decisionsTable = process.env.DB_COMBINED_TABLE_ADDRESS_DECISIONS;

/**
 * Decisions taken by hand in the address validation on the source addresses not combined automatically. A
 * source address is identified by its source, its id (`id_provinc` for the property registry,
 * `identifiant_unique_adresse` for the RQA), its civic number and its street name in the source, since a PR
 * feature can have addresses on several streets. Actions: `ignore` (not to combine), `postpone` (to validate
 * again later, e.g. under construction or not yet in the official data), and for a RQA address whose civic
 * suffix is neither a letter, a number nor a fraction (e.g. B6), `unit` or `suffix` (where it goes). `report`:
 * the correction of the address is to report to its source (RQA): only reported corrections are exported. A
 * reported address can have no action.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(decisionsTable, (table) => {
        table.enu('source', ['pr', 'rqa']).notNullable();
        table.string('source_id').notNullable();
        table.integer('civic_number').notNullable();
        table.string('source_street_name').notNullable();
        table.primary(['source', 'source_id', 'civic_number', 'source_street_name']);
        table.integer('municipality_code').notNullable();
        table.enu('action', ['ignore', 'postpone', 'unit', 'suffix']);
        table.boolean('report').notNullable().defaultTo(false);
        table.text('reason');
        table.timestamps(true, true);
        table.index('municipality_code');
    });
    await knex.raw(`ALTER TABLE ${decisionsTable} ADD CHECK (action IS NOT NULL OR report)`);
    await knex.raw(onUpdateTrigger(decisionsTable));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(decisionsTable);
};
