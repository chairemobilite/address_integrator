import { Knex } from 'knex';

const env = (name: string): string => {
    const value = process.env[name];
    if (!value) {
        throw new Error(`${name} is not set`);
    }
    return value;
};

const streetsTable = env('DB_COMBINED_TABLE_STREETS');
const municipalitiesSchema = env('DB_QUEBEC_MUNICIPALITIES_SCHEMA');
const municipalitiesTable = `${municipalitiesSchema}.${env('DB_QUEBEC_MUNICIPALITIES_TABLE_MUNICIPALITES')}`;
const boroughsTable = `${municipalitiesSchema}.${env('DB_QUEBEC_MUNICIPALITIES_TABLE_ARRONDISSEMENTS')}`;

const foreignKeys = [
    { column: 'municipality_code', refTable: municipalitiesTable, refColumn: 'code_int' },
    { column: 'borough_code', refTable: boroughsTable, refColumn: 'code' },
];

const replaceForeignKeys = async (
    knex: Knex,
    onDelete: string,
    onUpdate: string
): Promise<void> => {
    for (const { column, refTable, refColumn } of foreignKeys) {
        await knex.schema.alterTable(streetsTable, (table) => {
            table.dropForeign([column]);
        });
        await knex.schema.alterTable(streetsTable, (table) => {
            table
                .foreign(column)
                .references(refColumn)
                .inTable(refTable)
                .onDelete(onDelete)
                .onUpdate(onUpdate);
        });
    }
};

/**
 * Combined streets hold validated work and must not be deleted when a municipality or arrondissement
 * disappears from the boundaries import (ex: municipal merger): deletion is refused instead, and code
 * changes are propagated.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await replaceForeignKeys(knex, 'RESTRICT', 'CASCADE');
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await replaceForeignKeys(knex, 'CASCADE', 'NO ACTION');
};
