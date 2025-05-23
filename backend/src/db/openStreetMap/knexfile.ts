import { Knex } from 'knex';
import '../../dotenv.config.js';

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: process.env.DB_OPENSTREETMAP_NAME,
            host: process.env.DB_OPENSTREETMAP_HOST,
            port: Number(process.env.DB_OPENSTREETMAP_PORT),
            user: process.env.DB_OPENSTREETMAP_USER,
            password: process.env.DB_OPENSTREETMAP_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_openstreetmap',
            directory: './migrations',
        },
        searchPath:
            process.env.DB_OPENSTREETMAP_SCHEMA !== 'public' &&
            process.env.DB_OPENSTREETMAP_SCHEMA !== undefined
                ? [process.env.DB_OPENSTREETMAP_SCHEMA, 'public']
                : ['public'],
    },
};

export default config;
