# Database Integration Tests

This directory contains integration tests that require a real database connection. These tests are designed to verify that the database queries work correctly with actual PostgreSQL databases.

## Setup

### 1. Test Database

You'll need a PostgreSQL database for testing. It's recommended to use a separate database from your development database.

### 2. Environment Variables

Set the following environment variables to configure the test database connection:

```bash
# Required to enable integration tests
export RUN_INTEGRATION_TESTS=true

# Database connection
export TEST_DB_HOST="localhost"
export TEST_DB_PORT="5432"
export TEST_DB_USER="postgres"
export TEST_DB_PASSWORD="your_password"
export TEST_DB_NAME="address_integrator_test"
```

**Note**: The test environment uses the same table and schema naming pattern as production (`DB_OPENSTREETMAP_*`) but with a `TEST_` prefix. This ensures the test database structure matches production exactly, just in a separate database instance.

### 3. Database Schema

Make sure your test database has the required tables, with the latest migrations (from the repository root):

```bash
yarn migrate:test
```

Tests failing on a missing column or relation usually mean that the test database is not migrated.

## Running Tests

### Run All Integration Tests

```bash
# From the rust/backend directory
RUN_INTEGRATION_TESTS=true cargo test --tests

# Or with environment file
source .env.test
cargo test --tests
```

### Run Specific Test Files

```bash
# Run only OpenStreetMap integration tests
RUN_INTEGRATION_TESTS=true cargo test --test openstreetmap_integration_tests

# Run with output
RUN_INTEGRATION_TESTS=true cargo test --test openstreetmap_integration_tests -- --nocapture
```

### Skip Integration Tests

If you don't set `RUN_INTEGRATION_TESTS=true`, the integration tests will be skipped automatically:

```bash
# This will skip integration tests
cargo test --tests
```

## Test Structure

### Common Utilities (`common/mod.rs`)

- `create_test_pool()`: Creates a connection pool to the test database (sets `TEST_MODE=true`)
- `skip_if_no_integration_tests!()`: Macro to skip tests when disabled
- `ensure_test_municipality_exists()`: Creates a test municipality, referenced by the test streets

### Test Files

- `combined_addresses_integration_tests.rs`: Update of the points of the combined addresses
- `combined_streets_crud_integration_tests.rs`: Insert and update of a combined street (`upsert_combined`)
- `openstreetmap_integration_tests.rs`: Tests for OpenStreetMap queries
- `osm_streets_import_integration_tests.rs`: Insert of the OSM streets and their localized tags (`insert_streets`)
- `osm_street_links_integration_tests.rs`: Links of the OSM streets to the sections of a split street, kept when the OSM streets are downloaded again
- `street_validation_actions_integration_tests.rs`: Street validation actions (keep, future, perfect match, split, replace, add alternate, edit, undo of these links, ignore, errored) saved in the combined tables
- `rqa_history_integration_tests.rs`: Versions of the RQA added to the history of its addresses, `update-rqa` CLI, in rolled-back transactions
- `rqa_removed_address_integration_tests.rs`: Rows of the addresses removed from the RQA among the sources of an address
- `quebec_odonyms_integration_tests.rs`: Quebec odonyms CSV import, street names (discriminator of the duplicated names), reported differences
- `quebec_toponyms_integration_tests.rs`: `import-quebec-toponyms` CLI (rows replaced, invalid file), on copies of the desofficialized toponyms table
- `quebec_municipalities_integration_tests.rs`: `syncFromBoundaries.sql` of the municipality boundaries import, on copies of the tables in a rolled-back transaction
- More test files can be added for other modules

The tests run in parallel: each test uses its own municipality code or ids (listed at the top of its file) and only cleans up its own data.

## Best Practices

1. **Isolation**: Each test should clean up its own data
2. **Transactions**: Use transactions for test data when possible
3. **Unique IDs**: Use unique identifiers in test data to avoid conflicts
4. **Environment Separation**: Always use a separate test database
5. **Documentation**: Document any special setup requirements for new tests

## Example .env.test File

Create a `.env.test` file in the `rust/backend` directory:

```bash
RUN_INTEGRATION_TESTS=true

# Database connection
TEST_DB_HOST=localhost
TEST_DB_PORT=5432
TEST_DB_USER=postgres
TEST_DB_PASSWORD=your_password
TEST_DB_NAME=address_integrator_test

# Schema and table names
TEST_DB_OPENSTREETMAP_SCHEMA=test_openstreetmap
TEST_DB_OPENSTREETMAP_TABLE_STREETS=openstreetmap_streets
TEST_DB_OPENSTREETMAP_TABLE_LOCALIZED_TAGS=openstreetmap_localized_tags
```

Then source it before running tests:

```bash
source .env.test
cargo test --tests
```

## Troubleshooting

### Connection Errors

- Verify your database is running
- Check connection parameters
- Ensure the test database exists
- Verify user permissions

### Schema Errors

- Make sure migrations have been applied to the test database
- Check that the schema name matches your configuration
- Verify table names match the expected names

### Test Failures

- Check that test data is being properly cleaned up
- Verify that tests aren't interfering with each other
- Look for unique constraint violations from previous test runs
