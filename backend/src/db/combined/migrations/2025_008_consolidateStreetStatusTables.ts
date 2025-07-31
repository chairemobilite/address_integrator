/* eslint-disable no-console */
import { Knex } from 'knex';

if (!process.env.DB_COMBINED_TABLE_STREETS) {
    throw new Error('DB_COMBINED_TABLE_STREETS is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_IGNORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_IGNORED is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_ERRORED) {
    throw new Error('DB_COMBINED_TABLE_STREETS_ERRORED is not set');
}

if (!process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR) {
    throw new Error('DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR is not set');
}

const combinedStreetsTableName = process.env.DB_COMBINED_TABLE_STREETS;
const ignoredTableName = process.env.DB_COMBINED_TABLE_STREETS_IGNORED;
const erroredTableName = process.env.DB_COMBINED_TABLE_STREETS_ERRORED;
const missingDiscriminatorTableName =
    process.env.DB_COMBINED_TABLE_STREETS_WITH_MISSING_DISCRIMINATOR;

export async function up(knex: Knex): Promise<void> {
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        table.integer('municipality_code').nullable().alter();
        table.string('corrected').nullable().alter();
    });

    // Step 1: Add new status columns to combined_streets table
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        table.boolean('is_ignored').notNullable().defaultTo(false);
        table.string('ignored_reason').nullable();
        table.boolean('is_errored').notNullable().defaultTo(false);
        table.string('error_reason').nullable();
        table.boolean('is_missing_discriminator').notNullable().defaultTo(false);
    });

    // Step 2: Add indexes for the new columns for better query performance
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        table.index('is_ignored');
        table.index('is_errored');
        table.index('is_missing_discriminator');
    });

    // Create missing records from ignored table (municipality-specific)
    await knex.raw(`
        INSERT INTO "${combinedStreetsTableName}" (
            municipality_code, normalized, is_ignored, ignored_reason
        )
        SELECT DISTINCT 
            i.municipality_code,
            i.normalized,
            true as is_ignored,
            i.reason as ignored_reason
        FROM "${ignoredTableName}" i
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = i.normalized AND 
            c.municipality_code = i.municipality_code
        )
        WHERE c.id IS NULL AND i.municipality_code IS NOT NULL;
    `);

    // Create missing records from ignored table (global ignores with municipality_code = NULL)
    await knex.raw(`
        INSERT INTO "${combinedStreetsTableName}" (
            municipality_code, normalized, is_ignored, ignored_reason
        )
        SELECT DISTINCT 
            NULL::integer as municipality_code,
            i.normalized,
            true as is_ignored,
            i.reason as ignored_reason
        FROM "${ignoredTableName}" i
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = i.normalized AND 
            c.municipality_code IS NULL
        )
        WHERE c.id IS NULL AND i.municipality_code IS NULL;
    `);

    // Create missing records from errored table
    await knex.raw(`
        INSERT INTO "${combinedStreetsTableName}" (
            municipality_code, normalized, is_errored, error_reason
        )
        SELECT DISTINCT 
            e.municipality_code,
            e.normalized,
            true as is_errored,
            e.reason as error_reason
        FROM "${erroredTableName}" e
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = e.normalized AND 
            c.municipality_code = e.municipality_code
        )
        WHERE c.id IS NULL;
    `);

    // Create missing records from missing discriminator table
    await knex.raw(`
        INSERT INTO "${combinedStreetsTableName}" (
            municipality_code, normalized, is_missing_discriminator
        )
        SELECT DISTINCT 
            m.municipality_code,
            m.normalized,
            true as is_missing_discriminator
        FROM "${missingDiscriminatorTableName}" m
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = m.normalized AND 
            c.municipality_code = m.municipality_code
        )
        WHERE c.id IS NULL;
    `);

    // Handle municipality-specific ignores
    await knex.raw(`
        UPDATE "${combinedStreetsTableName}" 
        SET is_ignored = true, ignored_reason = i.reason
        FROM "${ignoredTableName}" i
        WHERE "${combinedStreetsTableName}".normalized = i.normalized 
        AND "${combinedStreetsTableName}".municipality_code = i.municipality_code
        AND i.municipality_code IS NOT NULL;
    `);

    // Handle global ignores (municipality_code IS NULL)
    await knex.raw(`
        UPDATE "${combinedStreetsTableName}" 
        SET is_ignored = true, ignored_reason = i.reason
        FROM "${ignoredTableName}" i
        WHERE "${combinedStreetsTableName}".normalized = i.normalized 
        AND i.municipality_code IS NULL;
    `);

    // Update existing records from errored table
    await knex.raw(`
        UPDATE "${combinedStreetsTableName}" 
        SET is_errored = true, error_reason = e.reason
        FROM "${erroredTableName}" e
        WHERE "${combinedStreetsTableName}".normalized = e.normalized 
        AND "${combinedStreetsTableName}".municipality_code = e.municipality_code;
    `);

    // Update existing records from missing discriminator table
    await knex.raw(`
        UPDATE "${combinedStreetsTableName}" 
        SET is_missing_discriminator = true
        FROM "${missingDiscriminatorTableName}" m
        WHERE "${combinedStreetsTableName}".normalized = m.normalized 
        AND "${combinedStreetsTableName}".municipality_code = m.municipality_code;
    `);

    // Check for ignored entries that weren't migrated
    const unmatchedIgnored = await knex.raw(`
        SELECT i.normalized, i.municipality_code, i.reason
        FROM "${ignoredTableName}" i
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = i.normalized AND 
            (
                (i.municipality_code IS NULL) OR 
                (c.municipality_code = i.municipality_code)
            )
        )
        WHERE c.id IS NULL;
    `);

    if (unmatchedIgnored.rows.length > 0) {
        console.warn(
            `WARNING: ${unmatchedIgnored.rows.length} ignored entries could not be matched to combined_streets:`
        );
        const globalIgnores = unmatchedIgnored.rows.filter(
            (row: { municipality_code: number | null }) => row.municipality_code === null
        );
        const municipalIgnores = unmatchedIgnored.rows.filter(
            (row: { municipality_code: number | null }) => row.municipality_code !== null
        );

        if (globalIgnores.length > 0) {
            console.warn(`  - ${globalIgnores.length} global ignores (municipality_code IS NULL):`);
            globalIgnores.forEach((row: { normalized: string; reason?: string }) =>
                console.warn(`    ${row.normalized} - ${row.reason || 'No reason'}`)
            );
            console.warn(
                "  Note: Global ignores require manual review as they don't map to specific municipalities."
            );
        }

        if (municipalIgnores.length > 0) {
            console.warn(
                `  - ${municipalIgnores.length} municipality-specific ignores that had no matching combined_streets:`
            );
            municipalIgnores.forEach(
                (row: { normalized: string; municipality_code: number; reason?: string }) =>
                    console.warn(
                        `    ${row.normalized} (municipality ${row.municipality_code}) - ${row.reason || 'No reason'}`
                    )
            );
        }
    }

    // Check for errored entries that weren't migrated
    const unmatchedErrored = await knex.raw(`
        SELECT e.normalized, e.municipality_code, e.reason
        FROM "${erroredTableName}" e
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = e.normalized AND 
            c.municipality_code = e.municipality_code
        )
        WHERE c.id IS NULL;
    `);

    if (unmatchedErrored.rows.length > 0) {
        console.warn(
            `WARNING: ${unmatchedErrored.rows.length} errored entries could not be matched to combined_streets:`,
            unmatchedErrored.rows
        );
    }

    // Check for missing discriminator entries that weren't migrated
    const unmatchedMissingDiscriminator = await knex.raw(`
        SELECT m.normalized, m.municipality_code
        FROM "${missingDiscriminatorTableName}" m
        LEFT JOIN "${combinedStreetsTableName}" c ON (
            c.normalized = m.normalized AND 
            c.municipality_code = m.municipality_code
        )
        WHERE c.id IS NULL;
    `);

    if (unmatchedMissingDiscriminator.rows.length > 0) {
        console.warn(
            `WARNING: ${unmatchedMissingDiscriminator.rows.length} missing discriminator entries could not be matched to combined_streets:`,
            unmatchedMissingDiscriminator.rows
        );
    }

    // Step 6: Drop the old tables (only if verification passed)
    if (
        unmatchedIgnored.rows.length === 0 &&
        unmatchedErrored.rows.length === 0 &&
        unmatchedMissingDiscriminator.rows.length === 0
    ) {
        await knex.schema.dropTableIfExists(missingDiscriminatorTableName);
        await knex.schema.dropTableIfExists(erroredTableName);
        await knex.schema.dropTableIfExists(ignoredTableName);

        if (unmatchedIgnored.rows.length > 0) {
            console.warn(
                'Note: Some global ignores could not be automatically migrated and may need manual review.'
            );
        }
    } else {
        console.error('Migration completed with warnings. Old tables preserved for manual review.');
    }
}

export async function down(knex: Knex): Promise<void> {
    // This is a destructive operation, so we'll keep it simple
    // Remove the new columns from combined_streets
    await knex.schema.alterTable(combinedStreetsTableName, (table) => {
        table.dropIndex(['is_ignored']);
        table.dropIndex(['is_errored']);
        table.dropIndex(['is_missing_discriminator']);

        table.dropColumn('is_ignored');
        table.dropColumn('ignored_reason');
        table.dropColumn('is_errored');
        table.dropColumn('error_reason');
        table.dropColumn('is_missing_discriminator');

        table.integer('municipality_code').notNullable().alter();
        table.string('corrected').notNullable().alter();
    });
}
