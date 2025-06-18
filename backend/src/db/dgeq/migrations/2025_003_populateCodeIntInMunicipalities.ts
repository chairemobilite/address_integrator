import { Knex } from 'knex';

// Table names from environment variables with defaults
const municipalitiesTableName = process.env.DB_DGEQ_TABLE_MUNICIPALITIES || 'municipalities';

export const up = async function (knex: Knex): Promise<void> {
    // Update code_int column by removing padding zeros and spaces from code column
    // SQL logic:
    // 1. Remove all spaces from code: REPLACE(code, ' ', '')
    // 2. Remove leading zeros: LTRIM(result, '0')
    // 3. Handle edge case where code is all zeros by ensuring we don't get empty string
    // 4. Convert to integer
    await knex.raw(`
        UPDATE ${municipalitiesTableName} 
        SET code_int = CASE 
            WHEN LTRIM(REPLACE(code, ' ', ''), '0') = '' THEN 0
            ELSE CAST(LTRIM(REPLACE(code, ' ', ''), '0') AS INTEGER)
        END
        WHERE code IS NOT NULL
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Reset code_int column to NULL
    await knex.raw(`
        UPDATE ${municipalitiesTableName} 
        SET code_int = NULL
    `);
};
