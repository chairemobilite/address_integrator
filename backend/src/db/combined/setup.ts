import { Knex } from 'knex';
import { db } from './connection.js';

export const setupCombinedStreetsDatabase = async (knex: Knex): Promise<void> => {
    try {
        // Enable PostGIS extension
        await knex.raw('CREATE EXTENSION IF NOT EXISTS postgis');
        await knex.raw('CREATE EXTENSION IF NOT EXISTS "uuid-ossp"');
        // Accent insensitive street name searches
        await knex.raw('CREATE EXTENSION IF NOT EXISTS unaccent');

        // Create schema
        const schema = process.env.DB_COMBINED_SCHEMA || 'public';
        await knex.raw(`CREATE SCHEMA IF NOT EXISTS "${schema}"`);

        /* eslint-disable no-console */
        console.log('✅ PostGIS extension and schema setup completed successfully');
        /* eslint-enable no-console */
    } catch (error) {
        /* eslint-disable no-console */
        console.error('❌ Error setting up PostGIS extension and schema:', error);
        /* eslint-enable no-console */
        throw error;
    }
};

setupCombinedStreetsDatabase(db).then(() => {
    process.exit(0);
});
