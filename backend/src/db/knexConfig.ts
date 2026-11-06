import { Knex } from 'knex';
import '../dotenv.config.js';

/**
 * Knex configuration of the migrations of a source, in its own schema, on the database of the
 * environment (the test database when TEST_MODE is true). The migrations are in the `migrations`
 * folder next to the knexfile.
 * @param schemaVariable Environment variable of the schema of the source, ex: DB_RQA_SCHEMA
 * @param migrationsTable Table of the applied migrations of the source, ex: knex_migrations_rqa
 * @returns The configuration of the knexfile, by environment
 */
export const knexConfig = (
    schemaVariable: string,
    migrationsTable: string
): { [key: string]: Knex.Config } => {
    const schema = process.env[schemaVariable];
    if (schema === undefined) {
        throw new Error(`env variable ${schemaVariable} is not set`);
    }
    const isTestMode = process.env.TEST_MODE === 'true';
    return {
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
                tableName: migrationsTable,
                directory: './migrations',
            },
            searchPath: schema === 'public' ? ['public'] : [schema, 'public'],
        },
    };
};
