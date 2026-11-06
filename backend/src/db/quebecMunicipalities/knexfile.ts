import { knexConfig } from '../knexConfig.js';

export default knexConfig(
    'DB_QUEBEC_MUNICIPALITIES_SCHEMA',
    'knex_migrations_quebec_municipalities'
);
