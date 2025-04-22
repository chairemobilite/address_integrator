import { Knex } from 'knex';
import '../../dotenv.config.js';

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: process.env.DB_QUEBEC_ODONYMS_NAME,
            host: process.env.DB_QUEBEC_ODONYMS_HOST,
            port: Number(process.env.DB_QUEBEC_ODONYMS_PORT),
            user: process.env.DB_QUEBEC_ODONYMS_USER,
            password: process.env.DB_QUEBEC_ODONYMS_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_quebec_odonyms',
            directory: './migrations',
        },
        searchPath:
            process.env.DB_QUEBEC_ODONYMS_SCHEMA !== 'public' &&
            process.env.DB_QUEBEC_ODONYMS_SCHEMA !== undefined
                ? [process.env.DB_QUEBEC_ODONYMS_SCHEMA, 'public']
                : ['public'],
    },
};

export default config;
