import { Knex } from 'knex';
import { db } from './connection.js';

/**
 * Create the PostGIS extension and the RQA schema if they do not exist.
 * @param knex Knex instance already configured for the RQA schema
 */
export const setupRqaDatabase = async (knex: Knex): Promise<void> => {
    try {
        await knex.raw('CREATE EXTENSION IF NOT EXISTS postgis');

        const schema = process.env.DB_RQA_SCHEMA;
        if (schema === undefined) {
            throw new Error('env variable DB_RQA_SCHEMA is not set');
        }
        await knex.raw(`CREATE SCHEMA IF NOT EXISTS "${schema}"`);

        /* eslint-disable no-console */
        console.log('✅ PostGIS extension and RQA schema setup completed successfully');
        /* eslint-enable no-console */
    } catch (error) {
        /* eslint-disable no-console */
        console.error('❌ Error setting up RQA schema:', error);
        /* eslint-enable no-console */
        throw error;
    }
};

setupRqaDatabase(db).then(() => {
    process.exit(0);
});
