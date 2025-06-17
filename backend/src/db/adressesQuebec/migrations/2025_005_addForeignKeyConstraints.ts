import { Knex } from 'knex';

if (process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_LOTS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_LOTS is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_UNITS is not set');
}

const addressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES;
const streetsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const unitsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS;
const noLotAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_LOTS;
const cpAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES;
const addressesWithStreetNamesViewName = process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES + '_routes';

export const up = async function (knex: Knex): Promise<void> {
    // Add foreign key constraint from addressesTableName to streetsTableName
    // First, handle empty string values by setting them to NULL
    await knex.raw(`UPDATE ${addressesTableName} SET idrte = NULL WHERE idrte = ''`);

    // Add the foreign key constraint
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.foreign('idrte').references('idrte').inTable(streetsTableName);
    });

    // Add foreign key constraints for units table
    await knex.raw(`UPDATE ${unitsTableName} SET idadr = NULL WHERE idadr = ''`);
    await knex.schema.alterTable(unitsTableName, (table) => {
        table.foreign('idadr').references('idadr').inTable(addressesTableName);
    });

    // Add foreign key constraints for lot and postal code tables
    await knex.raw(`UPDATE ${noLotAddressesTableName} SET idadr = NULL WHERE idadr = ''`);
    await knex.schema.alterTable(noLotAddressesTableName, (table) => {
        table.foreign('idadr').references('idadr').inTable(addressesTableName);
    });

    await knex.raw(`UPDATE ${noLotAddressesTableName} SET idunite = NULL WHERE idunite = ''`);
    await knex.schema.alterTable(noLotAddressesTableName, (table) => {
        table.foreign('idunite').references('idunite').inTable(unitsTableName);
    });

    await knex.raw(`UPDATE ${cpAddressesTableName} SET idadr = NULL WHERE idadr = ''`);
    await knex.schema.alterTable(cpAddressesTableName, (table) => {
        table.foreign('idadr').references('idadr').inTable(addressesTableName);
    });

    await knex.raw(`UPDATE ${cpAddressesTableName} SET idunite = NULL WHERE idunite = ''`);
    await knex.schema.alterTable(cpAddressesTableName, (table) => {
        table.foreign('idunite').references('idunite').inTable(unitsTableName);
    });

    // Create the view joining addresses with street names
    await knex.raw(`
        CREATE VIEW ${addressesWithStreetNamesViewName} AS
        SELECT
            a.*,
            r.gaodoreclg,
            r.drodoreclg
        FROM ${addressesTableName} a
        LEFT JOIN ${streetsTableName} r ON a.idrte = r.idrte;
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop the view first
    await knex.raw(`DROP VIEW IF EXISTS ${addressesWithStreetNamesViewName}`);

    // Drop foreign key constraints
    await knex.schema.alterTable(cpAddressesTableName, (table) => {
        table.dropForeign(['idunite']);
        table.dropForeign(['idadr']);
    });

    await knex.schema.alterTable(noLotAddressesTableName, (table) => {
        table.dropForeign(['idunite']);
        table.dropForeign(['idadr']);
    });

    await knex.schema.alterTable(unitsTableName, (table) => {
        table.dropForeign(['idadr']);
    });

    await knex.schema.alterTable(addressesTableName, (table) => {
        table.dropForeign(['idrte']);
    });
};
