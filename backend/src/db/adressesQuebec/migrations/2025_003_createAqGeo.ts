import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_STREETS is not set');
}

if (process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS === undefined) {
    throw new Error('env variable DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS is not set');
}

const streetsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_STREETS;
const postalCodePointsTableName = process.env.DB_ADRESSES_QUEBEC_TABLE_POSTAL_CODE_POINTS;

export const up = async function (knex: Knex): Promise<void> {
    // Create streets table (LineString) - Main streets table
    // Only create if it doesn't exist (AQ schema is setup separately in production)
    const streetsTableExists = await knex.schema.hasTable(streetsTableName);
    if (!streetsTableExists) {
        await knex.schema.createTable(streetsTableName, (table) => {
            table.increments('ogc_fid').primary();
            table.string('idrte', 32).unique();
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
            table.string('street_name_left');
            table.string('street_name_right');
            table.integer('code_int_left');
            table.integer('code_int_right');
            table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
            table.timestamp('updated_at');

            // Indexes
            table.index('idrte', `${streetsTableName}_idrte_idx`);
            table.index('geog', `${streetsTableName}_geog_idx`, 'GIST');
            table.index('street_name_left', `${streetsTableName}_street_name_left_idx`);
            table.index('street_name_right', `${streetsTableName}_street_name_right_idx`);
            table.index('code_int_left', `${streetsTableName}_code_int_left_idx`);
            table.index('code_int_right', `${streetsTableName}_code_int_right_idx`);
        });
    }

    // Create postal codes points table
    // Only create if it doesn't exist (AQ schema is setup separately in production)
    const postalCodeTableExists = await knex.schema.hasTable(postalCodePointsTableName);
    if (!postalCodeTableExists) {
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
    }

    // Create trigger function for automatically updating street names
    await knex.raw(`
        CREATE OR REPLACE FUNCTION update_street_names_${streetsTableName}()
        RETURNS TRIGGER AS $$
        BEGIN
            -- Update street_name_left from street name components
            NEW.street_name_left := REPLACE(
                TRIM(
                    CASE WHEN NEW.gaodogener != '' AND NEW.gaodogener IS NOT NULL THEN NEW.gaodogener ELSE '' END
                    || CASE WHEN NEW.gaodoparti != '' AND NEW.gaodoparti IS NOT NULL THEN (' ' || NEW.gaodoparti) ELSE '' END
                    || CASE WHEN NEW.gaodospeci != '' AND NEW.gaodospeci IS NOT NULL THEN (' ' || NEW.gaodospeci) ELSE '' END
                    || CASE WHEN NEW.gaodoorien != '' AND NEW.gaodoorien IS NOT NULL THEN (' ' || NEW.gaodoorien) ELSE '' END
                )
                || CASE WHEN NEW.gaododiscr != '' AND NEW.gaododiscr IS NOT NULL THEN (' (' || NEW.gaododiscr || ')') ELSE '' END, 
                ''' ', ''''
            );

            -- Update street_name_right from street name components  
            NEW.street_name_right := REPLACE(
                TRIM(
                    CASE WHEN NEW.drodogener != '' AND NEW.drodogener IS NOT NULL THEN NEW.drodogener ELSE '' END
                    || CASE WHEN NEW.drodoparti != '' AND NEW.drodoparti IS NOT NULL THEN (' ' || NEW.drodoparti) ELSE '' END
                    || CASE WHEN NEW.drodospeci != '' AND NEW.drodospeci IS NOT NULL THEN (' ' || NEW.drodospeci) ELSE '' END
                    || CASE WHEN NEW.drodoorien != '' AND NEW.drodoorien IS NOT NULL THEN (' ' || NEW.drodoorien) ELSE '' END
                )
                || CASE WHEN NEW.drododiscr != '' AND NEW.drododiscr IS NOT NULL THEN (' (' || NEW.drododiscr || ')') ELSE '' END, 
                ''' ', ''''
            );

            RETURN NEW;
        END;
        $$ LANGUAGE plpgsql;
    `);

    // Create triggers for INSERT and UPDATE operations
    await knex.raw(`
        CREATE TRIGGER trigger_update_street_names_${streetsTableName}_insert
        BEFORE INSERT ON ${streetsTableName}
        FOR EACH ROW
        EXECUTE FUNCTION update_street_names_${streetsTableName}();
    `);

    await knex.raw(`
        CREATE TRIGGER trigger_update_street_names_${streetsTableName}_update
        BEFORE UPDATE ON ${streetsTableName}
        FOR EACH ROW
        EXECUTE FUNCTION update_street_names_${streetsTableName}();
    `);

    // Add update triggers for timestamps
    await knex.raw(onUpdateTrigger(streetsTableName));
    await knex.raw(onUpdateTrigger(postalCodePointsTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop triggers first
    await knex.raw(
        `DROP TRIGGER IF EXISTS trigger_update_street_names_${streetsTableName}_insert ON ${streetsTableName};`
    );
    await knex.raw(
        `DROP TRIGGER IF EXISTS trigger_update_street_names_${streetsTableName}_update ON ${streetsTableName};`
    );

    // Drop the trigger function
    await knex.raw(`DROP FUNCTION IF EXISTS update_street_names_${streetsTableName}();`);

    // Drop tables
    await knex.schema.dropTableIfExists(postalCodePointsTableName);
    await knex.schema.dropTableIfExists(streetsTableName);
};
