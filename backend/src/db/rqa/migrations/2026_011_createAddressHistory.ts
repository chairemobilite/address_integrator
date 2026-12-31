import { Knex } from 'knex';

const versionsTable = 'address_versions';
const historyTable = 'address_history';
const changesTable = 'address_changes';

/** Kinds of the changes of an address between two versions */
const CHANGE_KINDS = [
    'absent',
    'returned',
    'end_date',
    'civic_number',
    'unit',
    'street',
    'postal_code',
    'municipality',
    'lot',
    'point',
];

/**
 * History of the RQA addresses through its versions (monthly files, whose date is `date_diffusion_version`), filled by
 * `update-rqa` from the oldest version to the latest one. The addresses table only has the current version.
 *
 * - `address_versions`: one row per version added to the history. `file_name` is the name of its file with its
 *   directory, the date of publication for a downloaded file (`2026-12-28/RQA_GPKG.zip`).
 * - `address_history`: one row per address ever seen (`identifiant_unique_adresse`), in its last known state.
 *   `last_version` is the last version with an address missing from the following one, null while the address is in the
 *   latest version of the history. `date_fin` is given by the RQA to some of the addresses it removes: an address can
 *   have one and still be in the latest version, or disappear without one. The dates are the days in Quebec: some
 *   versions give the time and others do not.
 * - `address_changes`: what changed in an address in `version`, with its former and new values as text: absent from this
 *   version, returned in it, or a new value of a field. A point is changed when it moved more than 10 m.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(versionsTable, (table) => {
        table.date('version').primary();
        table.string('file_name').notNullable();
        table.integer('address_count').notNullable();
        table.timestamp('created_at').defaultTo(knex.fn.now());
    });
    await knex.schema.createTable(historyTable, (table) => {
        table.string('identifiant_unique_adresse').primary();
        table.date('first_version').notNullable();
        table.date('last_version');
        table.date('date_creation');
        table.date('date_fin');
        table.integer('numero_municipal');
        table.string('numero_municipal_suffixe');
        table.string('numero_unite');
        table.string('odonyme_recompose_normal');
        table.string('code_postal');
        table.integer('municipality_code');
        table.text('numero_lot');
        table.specificType('geog', 'geography(Point, 4326)');
        table.index(['municipality_code', 'first_version']);
        // The addresses removed from the RQA, looked for on the map and by street, are few among all
        table.index(
            ['municipality_code', 'odonyme_recompose_normal', 'numero_municipal'],
            `${historyTable}_removed_index`,
            {
                predicate: knex.whereRaw('last_version IS NOT NULL OR date_fin IS NOT NULL'),
            }
        );
    });
    await knex.schema.createTable(changesTable, (table) => {
        table.increments('id');
        table
            .string('identifiant_unique_adresse')
            .notNullable()
            .references('identifiant_unique_adresse')
            .inTable(historyTable)
            .index();
        table.date('version').notNullable().references('version').inTable(versionsTable);
        table.string('kind').notNullable().checkIn(CHANGE_KINDS);
        table.text('old_value');
        table.text('new_value');
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(changesTable);
    await knex.schema.dropTable(historyTable);
    await knex.schema.dropTable(versionsTable);
};
