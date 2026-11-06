import { knexConfig } from '../knexConfig.js';

// land role schema and table should not be created here, it should already exist. No migration needed.
export default knexConfig('DB_PROPERTY_REGISTRY_SCHEMA', 'knex_migrations_property_registry');
