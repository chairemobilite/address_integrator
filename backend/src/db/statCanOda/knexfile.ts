import { Knex } from 'knex';
import '../../dotenv.config.js';

const config: { [key: string]: Knex.Config } = {
    development: {
        client: 'postgresql',
        connection: {
            database: process.env.DB_STAT_CAN_ODA_NAME,
            host: process.env.DB_STAT_CAN_ODA_HOST,
            port: Number(process.env.DB_STAT_CAN_ODA_PORT),
            user: process.env.DB_STAT_CAN_ODA_USER,
            password: process.env.DB_STAT_CAN_ODA_PASSWORD,
        },
        pool: {
            min: 2,
            max: 10,
        },
        migrations: {
            tableName: 'knex_migrations_stat_can_oda',
            directory: './migrations',
        },
        searchPath:
            process.env.DB_STAT_CAN_ODA_SCHEMA !== 'public' &&
            process.env.DB_STAT_CAN_ODA_SCHEMA !== undefined
                ? [process.env.DB_STAT_CAN_ODA_SCHEMA, 'public']
                : ['public'],
    },
};

export default config;
