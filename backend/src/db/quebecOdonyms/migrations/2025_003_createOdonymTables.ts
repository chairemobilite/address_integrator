import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

const officialTableName = process.env.DB_QUEBEC_ODONYMS_OFFICIAL_TABLE || 'quebec_official_odonyms';
const desofficializedTableName =
    process.env.DB_QUEBEC_ODONYMS_DESOFFICIALIZED_TABLE || 'quebec_desofficialized_odonyms';

export const up = async function (knex: Knex): Promise<void> {
    // Create official odonyms table
    await knex.schema.createTable(officialTableName, (table) => {
        table.integer('id').primary();
        table.string('name');
        table.string('mtq_number');
        table.string('entity_type');
        table.integer('geographic_code'); // municipality code
        table.string('municipality');
        table.string('designation');
        table.integer('geographic_code_before_merger');
        table.string('municipality_before_merger');
        table.string('designation_before_merger');
        table.date('decision_date');
        table.date('publication_date');
        table.string('linguistic_origin');
        table.string('specific_part');
        table.string('generic_part');
        table.string('gender');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('name');
        table.index('mtq_number');
        table.index('geographic_code');
    });

    // Create desofficialized odonyms table
    await knex.schema.createTable(desofficializedTableName, (table) => {
        table.increments('id').primary();
        table.integer('original_id'); // can have duplicates, but is unique on original_id/official_name_id
        table.string('former_official_name');
        table.integer('official_name_id'); // this is a foreign key to the official odonyms table, but some keys are not existing in the official table, so we disable foreign key checks
        table.string('official_name');
        table.string('entity_type');
        table.integer('geographic_code');
        table.string('municipality');
        table.string('designation');
        table.string('geographic_code_before_merger');
        table.string('municipality_before_merger');
        table.string('designation_before_merger');
        table.date('decision_date');
        table.string('linguistic_origin');
        table.string('specific_part');
        table.string('generic_part');
        table.string('gender');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');

        // Add indexes
        table.index('former_official_name');
        table.index('official_name_id');
        table.index('official_name');
        table.index('geographic_code');
        table.index('original_id');
    });

    // Add update triggers
    await knex.raw(onUpdateTrigger(officialTableName));
    await knex.raw(onUpdateTrigger(desofficializedTableName));
};

export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(desofficializedTableName);
    await knex.schema.dropTable(officialTableName);
};
