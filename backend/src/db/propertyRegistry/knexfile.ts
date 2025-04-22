import { Knex } from 'knex';
import '../../dotenv.config.js';

// land role schema and table should not be created here, it should already exist. No migration needed.

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: process.env.DB_PROPERTY_REGISTRY_NAME,
            host: process.env.DB_PROPERTY_REGISTRY_HOST,
            port: Number(process.env.DB_PROPERTY_REGISTRY_PORT),
            user: process.env.DB_PROPERTY_REGISTRY_USER,
            password: process.env.DB_PROPERTY_REGISTRY_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_property_registry',
            directory: './migrations',
        },
        searchPath: [process.env.DB_PROPERTY_REGISTRY_SCHEMA || 'public'],
    },
};

export default config;
