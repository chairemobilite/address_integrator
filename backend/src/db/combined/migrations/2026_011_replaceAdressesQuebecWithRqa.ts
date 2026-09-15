import { Knex } from 'knex';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS) {
    throw new Error('DB_COMBINED_TABLE_STREET_VALIDATIONS is not set');
}

if (!process.env.DB_COMBINED_TABLE_ADDRESSES) {
    throw new Error('DB_COMBINED_TABLE_ADDRESSES is not set');
}

if (!process.env.DB_RQA_SCHEMA) {
    throw new Error('DB_RQA_SCHEMA is not set');
}

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

const combinedSchema = process.env.DB_COMBINED_SCHEMA;
const streetsTable = process.env.DB_COMBINED_TABLE_STREETS;
const validationsTable = process.env.DB_COMBINED_TABLE_STREET_VALIDATIONS;
const addressesTable = process.env.DB_COMBINED_TABLE_ADDRESSES;
const rqaSchema = process.env.DB_RQA_SCHEMA;
const rqaAddressesTable = process.env.DB_RQA_TABLE_ADDRESSES;
const rqaIdsJoinTable = `${addressesTable}_rqa_ids`;
const aqIdadrJoinTable = `${addressesTable}_aq_idadr`;

/**
 * Convert existing databases that still have Adresses Québec columns/views
 * to RQA. Fresh installs already have RQA names from earlier migrations;
 * every step is skipped when the target already exists.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.aq_addresses;`);

    if (await knex.schema.hasTable(aqIdadrJoinTable)) {
        await knex.schema.dropTable(aqIdadrJoinTable);
    }

    await renameColumnIfNeeded(knex, streetsTable, 'aq_name', 'rqa_name');
    await renameColumnIfNeeded(knex, streetsTable, 'is_in_aq', 'is_in_rqa');
    await renameColumnIfNeeded(knex, validationsTable, 'related_to_aq', 'related_to_rqa');
    await renameColumnIfNeeded(knex, addressesTable, 'is_in_aq', 'is_in_rqa');

    await knex.raw(
        `ALTER TABLE ${combinedSchema}.${addressesTable} DROP COLUMN IF EXISTS aq_idunite CASCADE`
    );

    if (!(await knex.schema.hasTable(rqaIdsJoinTable))) {
        await knex.schema.createTable(rqaIdsJoinTable, (table) => {
            table.increments('id').primary();
            table
                .integer('combined_address_id')
                .notNullable()
                .references('id')
                .inTable(`${combinedSchema}.${addressesTable}`)
                .onDelete('CASCADE');
            table
                .string('rqa_id')
                .notNullable()
                .references('identifiant_unique_adresse')
                .inTable(`${rqaSchema}.${rqaAddressesTable}`)
                .onDelete('CASCADE');
            table.unique(['combined_address_id', 'rqa_id']);
            table.index('combined_address_id');
            table.index('rqa_id');
        });
    }

    await knex.raw(`
        CREATE OR REPLACE VIEW ${combinedSchema}.rqa_addresses AS
        SELECT
            addr.identifiant_unique_adresse AS rqa_id,
            c.id AS combined_id,
            c.uuid AS combined_uuid,
            CAST(
                CASE
                    WHEN addr.numero_unite ~ '^[0-9]+' THEN substring(addr.numero_unite from '^([0-9]+)')
                    ELSE NULL
                END AS INTEGER
            ) AS unit_number,
            addr.numero_municipal AS civic_number,
            CASE
                WHEN addr.numero_municipal_suffixe IS NOT NULL
                    AND addr.numero_municipal_suffixe !~ '^[0-9]+$'
                THEN addr.numero_municipal_suffixe
                ELSE NULL
            END AS civic_number_suffix,
            addr.municipality_code AS address_municipality_code,
            c.municipality_code AS combined_municipality_code,
            addr.odonyme_recompose_normal AS street_name,
            addr.code_postal AS address_postal_code,
            addr.numero_unite AS unit_label,
            c.corrected AS corrected_street_name,
            c.normalized AS normalized_street_name
        FROM ${rqaSchema}.${rqaAddressesTable} addr
        LEFT JOIN ${combinedSchema}.${streetsTable} c
            ON c.municipality_code = addr.municipality_code
            AND c.rqa_name = addr.odonyme_recompose_normal
        WHERE addr.numero_municipal IS NOT NULL
            AND addr.date_fin IS NULL
            AND (addr.etat IS NULL OR addr.etat <> 'Détruite');
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${combinedSchema}.rqa_addresses;`);
};

/**
 * Rename a column when the old name is present and the new name is not.
 * @param knex Knex instance
 * @param table Table name in the combined search path
 * @param from Current column name
 * @param to Target column name
 */
async function renameColumnIfNeeded(
    knex: Knex,
    table: string,
    from: string,
    to: string
): Promise<void> {
    const hasFrom = await knex.schema.hasColumn(table, from);
    const hasTo = await knex.schema.hasColumn(table, to);
    if (hasFrom && !hasTo) {
        await knex.schema.alterTable(table, (t) => {
            t.renameColumn(from, to);
        });
    }
}
