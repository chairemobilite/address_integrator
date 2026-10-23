import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_REGIONS) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_REGIONS is not set');
}

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_COMMUNAUTES_METROPOLITAINES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_COMMUNAUTES_METROPOLITAINES is not set');
}

const regionsTableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_REGIONS;
const metropolitanCommunitiesTableName =
    process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_COMMUNAUTES_METROPOLITAINES;

// Administrative regions (regio_s) and metropolitan communities (comet_s) from the
// "Découpages administratifs" GPKG, filled by syncFromBoundaries.sql
export const up = async function (knex: Knex): Promise<void> {
    for (const tableName of [regionsTableName, metropolitanCommunitiesTableName]) {
        await knex.schema.createTable(tableName, (table) => {
            table.increments('id').primary();
            table.string('code').notNullable().unique(); // ex: 06 for region Montréal, 663 for Communauté métropolitaine de Montréal
            table.string('name').notNullable();
            table.specificType('geog', 'geography(MultiPolygon, 4326)');
            table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
            table.timestamp('updated_at');
            table.index('geog', undefined, 'GIST');
        });
        await knex.raw(onUpdateTrigger(tableName));
    }
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(metropolitanCommunitiesTableName);
    await knex.schema.dropTableIfExists(regionsTableName);
};
