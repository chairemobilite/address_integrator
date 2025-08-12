import { Knex } from 'knex';

if (process.env.DB_ADRESSES_QUEBEC_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_ADDRESSES is not set');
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
const unitsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_UNITS;
const noLotAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_LOTS;
const cpAddressesTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODES;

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
    // Create main addresses table
    await knex.schema.createTable(addressesTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('idadr', 32);
        table.string('version', 10);
        table.string('statut', 3);
        table.date('datemodif');
        table.integer('nocivq');
        table.string('nocivqsuf', 5);
        table.integer('seqodo');
        table.string('codemun', 5);
        table.string('codearr', 5);
        table.string('categorie', 4);
        table.string('nolot', 7);
        table.integer('nosqnocivq');
        table.string('caractadr', 11);
        table.integer('nbunite');
        table.string('idrte', 32);
        table.string('coterte', 1);
        table.string('qualif', 10);
        table.string('etat', 13);
        table.specificType('geog', 'geography(Point, 4326)');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes and constraints
        table.index('idadr', `${addressesTableName}_idadr_idx`);
        table.index('idrte', `${addressesTableName}_idrte_idx`);
        table.index('geog', `${addressesTableName}_geog_idx`, 'GIST');
        table.unique('idadr', `${addressesTableName}_unique_idadr`);
    });

    // Create units table
    await knex.schema.createTable(unitsTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('idunite', 32).unique();
        table.string('idadr', 32);
        table.string('version', 10);
        table.string('statut', 3);
        table.date('datemodif');
        table.integer('nocivq');
        table.string('nocivqsuf', 3);
        table.string('nounite', 10);
        table.string('typeadr', 20);
        table.integer('seqodo');
        table.string('codemun', 5);
        table.string('codearr', 5);
        table.string('categorie', 4);
        table.string('nolot', 7);
        table.integer('nosqnocivq');
        table.string('caractadr', 11);
        table.string('idrte', 32);
        table.string('qualif', 10);
        table.string('etat', 13);
        table.specificType('geog', 'geography(Point, 4326)');
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Indexes and constraints
        table.index('idadr', `${unitsTableName}_idadr_idx`);
        table.index('idunite', `${unitsTableName}_idunite_idx`);
        table.index('geog', `${unitsTableName}_geog_idx`, 'GIST');
    });

    // Create lot number lookup table (no geometry)
    await knex.schema.createTable(noLotAddressesTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('version', 10);
        table.string('nolot', 7);
        table.string('idadr', 32);
        table.string('idunite', 32);
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });

    // Create postal code lookup table (no geometry)
    await knex.schema.createTable(cpAddressesTableName, (table) => {
        table.increments('ogc_fid').primary();
        table.string('version', 10);
        table.string('statut', 3);
        table.date('datemodif');
        table.string('codpos', 6);
        table.string('idadr', 32);
        table.string('idunite', 32);
        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });

    // Add update triggers
    await knex.raw(onUpdateTrigger(addressesTableName));
    await knex.raw(onUpdateTrigger(unitsTableName));
    await knex.raw(onUpdateTrigger(noLotAddressesTableName));
    await knex.raw(onUpdateTrigger(cpAddressesTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(cpAddressesTableName);
    await knex.schema.dropTableIfExists(noLotAddressesTableName);
    await knex.schema.dropTableIfExists(unitsTableName);
    await knex.schema.dropTableIfExists(addressesTableName);
};
