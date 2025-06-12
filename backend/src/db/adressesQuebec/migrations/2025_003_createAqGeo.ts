import { Knex } from 'knex';

if (process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS is not set');
}

const streetsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const postalCodePointsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS;

// Define the onUpdateTrigger function directly in this file
const onUpdateTrigger = function (table: string): string {
    return `
  CREATE TRIGGER ${table}_updated_at
  BEFORE UPDATE ON ${table}
  FOR EACH ROW
  EXECUTE PROCEDURE on_update_timestamp();
`;
};

export const up = async function (knex: Knex): Promise<void> {
    // Create streets table (LineString) - Main streets table
    await knex.schema.createTable(streetsTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('idrte', 32);
        table.string('version', 10);
        table.integer('norte');
        table.string('clsrte', 45);
        table.string('clsfnction', 23);
        table.string('caractrte', 33);
        table.string('gamunnom', 49);
        table.string('drmunnom', 49);
        table.string('gaarrnom', 44);
        table.string('drarrnom', 44);
        table.string('gaodogener', 14);
        table.string('gaodoparti', 6);
        table.string('gaodospeci', 39);
        table.string('gaodoorien', 10);
        table.string('gaodoreclg', 55);
        table.string('gaododiscr', 21);
        table.string('gaodotopos', 1);
        table.string('drodogener', 14);
        table.string('drodoparti', 6);
        table.string('drodospeci', 39);
        table.string('drodoorien', 10);
        table.string('drodoreclg', 55);
        table.string('drododiscr', 21);
        table.string('drodotopos', 1);
        table.string('gaparite', 1);
        table.string('drparite', 1);
        table.integer('gaminadr');
        table.string('gaminsuf', 3);
        table.integer('gamaxadr');
        table.string('gamaxsuf', 3);
        table.integer('drminadr');
        table.string('drminsuf', 3);
        table.integer('drmaxadr');
        table.string('drmaxsuf', 3);
        table.string('gestion', 54);
        table.string('producteur', 9);
        table.string('idproduct', 32);
        table.string('qualif', 1);
        table.specificType('geog', 'geography(LineString, 4326)');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('idrte', `${streetsTableName}_idrte_idx`);
        table.index('geog', `${streetsTableName}_geog_idx`, 'GIST');
        table.unique('idrte', `${streetsTableName}_unique_idrte`);
    });

    // Create postal codes points table
    await knex.schema.createTable(postalCodePointsTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('idcodpos', 32);
        table.string('version', 10);
        table.string('codpos', 6);
        table.integer('nbadr');
        table.specificType('geog', 'geography(Point, 4326)');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes
        table.index('codpos', `${postalCodePointsTableName}_codpos_idx`);
        table.index('geog', `${postalCodePointsTableName}_geog_idx`, 'GIST');
    });

    // Add update triggers
    await knex.raw(onUpdateTrigger(streetsTableName));
    await knex.raw(onUpdateTrigger(postalCodePointsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(postalCodePointsTableName);
    await knex.schema.dropTableIfExists(streetsTableName);
}; 