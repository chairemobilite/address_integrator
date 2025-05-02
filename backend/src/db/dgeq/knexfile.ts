import { Knex } from 'knex';
import '../../dotenv.config.js';

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: process.env.DB_DGEQ_NAME,
            host: process.env.DB_DGEQ_HOST,
            port: Number(process.env.DB_DGEQ_PORT),
            user: process.env.DB_DGEQ_USER,
            password: process.env.DB_DGEQ_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_dgeq',
            directory: './migrations',
        },
        searchPath:
            process.env.DB_DGEQ_SCHEMA !== 'public' && process.env.DB_DGEQ_SCHEMA !== undefined
                ? [process.env.DB_DGEQ_SCHEMA, 'public']
                : ['public'],
    },
};

export default config;
