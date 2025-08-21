import { Knex } from 'knex';

if (!process.env.DB_COMBINED_SCHEMA) {
    throw new Error('DB_COMBINED_SCHEMA is not set');
}

const canadaPostCacheTable = 'canada_post_cache';

export const up = async function (knex: Knex): Promise<void> {
    // Create Canada Post cache table
    await knex.schema.createTable(canadaPostCacheTable, (table) => {
        // Primary key
        table.increments('id').unique().notNullable().primary();

        // UUID with auto-generation
        table.uuid('uuid').unique().notNullable().defaultTo(knex.raw('gen_random_uuid()'));

        // Cache key fields (used to lookup existing responses)
        table.string('input_address').notNullable(); // The formatted address sent to Canada Post
        table.string('input_postal_code').nullable(); // The postal code sent (if any)
        table.integer('input_civic_number').notNullable(); // The civic number sent
        table.string('input_civic_suffix').nullable(); // The civic suffix sent (if any)

        // Canada Post API response data
        table.text('cp_response_text').nullable(); // The "text" field from Canada Post response
        table.text('cp_response_description').nullable(); // The "description" field from Canada Post response
        table.boolean('is_valid_match').notNullable().defaultTo(false); // True if 100% match (our validation logic)

        // Extracted response details for faster queries
        table.integer('cp_civic_number').nullable(); // Civic number extracted from CP response
        table.string('cp_civic_suffix').nullable(); // Civic suffix extracted from CP response
        table.string('cp_postal_code').nullable(); // Postal code from CP response

        // API metadata
        table.boolean('api_success').notNullable().defaultTo(false); // True if API call succeeded
        table.text('api_error_message').nullable(); // Error message if API call failed
        table.integer('api_response_time_ms').nullable(); // Response time in milliseconds

        // Cache metadata
        table.timestamp('cached_at').defaultTo(knex.raw('NOW()')); // When this response was cached
        table.timestamp('last_used_at').defaultTo(knex.raw('NOW()')); // When this cache entry was last used
        table.integer('use_count').notNullable().defaultTo(1); // How many times this cache entry has been used

        // Indexes for fast lookups
        table.index(
            ['input_address', 'input_civic_number', 'input_civic_suffix'],
            'idx_cp_cache_lookup'
        );
        table.index('input_postal_code');
        table.index('is_valid_match');
        table.index('api_success');
        table.index('cached_at');
        table.index('last_used_at');

        // Composite index for cache key uniqueness
        table.unique(
            ['input_address', 'input_civic_number', 'input_civic_suffix'],
            'unq_cp_cache_key'
        );
    });
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTableIfExists(canadaPostCacheTable);
};
