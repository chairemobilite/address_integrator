import { Knex } from 'knex';
import '../../dotenv.config.js';

if (process.env.DB_PROPERTY_REGISTRY_SCHEMA === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_SCHEMA is not set');
}

// Determine if we're in test mode
const isTestMode = process.env.TEST_MODE === 'true';

// land role schema and table should not be created here, it should already exist. No migration needed.

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: isTestMode ? process.env.TEST_DB_NAME : process.env.DB_NAME,
            host: isTestMode ? process.env.TEST_DB_HOST : process.env.DB_HOST,
            port: Number(isTestMode ? process.env.TEST_DB_PORT : process.env.DB_PORT),
            user: isTestMode ? process.env.TEST_DB_USER : process.env.DB_USER,
            password: isTestMode ? process.env.TEST_DB_PASSWORD : process.env.DB_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_property_registry',
            directory: './migrations',
        },
        searchPath: [process.env.DB_PROPERTY_REGISTRY_SCHEMA, 'public'],
    },
};

export default config;
