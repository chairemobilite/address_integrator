import { Knex } from 'knex';
import { db } from './connection.js';

/**
 * Create the PostGIS extension and the RQRR schema if they do not exist.
 * @param knex Knex instance already configured for the RQRR schema
 */
export const setupRqrrDatabase = async (knex: Knex): Promise<void> => {
    try {
        await knex.raw('CREATE EXTENSION IF NOT EXISTS postgis');

        const schema = process.env.DB_RQRR_SCHEMA;
        if (schema === undefined) {
            throw new Error('env variable DB_RQRR_SCHEMA is not set');
        }
        await knex.raw(`CREATE SCHEMA IF NOT EXISTS "${schema}"`);

        /* eslint-disable no-console */
        console.log('✅ PostGIS extension and RQRR schema setup completed successfully');
        /* eslint-enable no-console */
    } catch (error) {
        /* eslint-disable no-console */
        console.error('❌ Error setting up RQRR schema:', error);
        /* eslint-enable no-console */
        throw error;
    }
};

setupRqrrDatabase(db).then(() => {
    process.exit(0);
});
