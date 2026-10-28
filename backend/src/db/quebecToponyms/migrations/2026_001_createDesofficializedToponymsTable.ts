import { Knex } from 'knex';

const desofficializedTableName =
    process.env.DB_QUEBEC_TOPONYMS_TABLE_DESOFFICIALIZED || 'desofficialized_toponyms';

/**
 * Desofficialized toponyms of the Commission de toponymie (Données Québec CSV « Toponymes désofficialisés »),
 * replaced at each import. Used for the spelling of the former municipality names (entity types starting with
 * « Municipalité »), suggested as discriminators when splitting a street. Their coordinates are not used: the
 * former municipalities of a merged municipality all have the point of the current one.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(desofficializedTableName, (table) => {
        table.increments('id').primary();
        // Identifiant of the CSV, not unique (one row per official name it was replaced by)
        table.integer('original_id').notNullable();
        table.string('former_official_name').notNullable();
        // Official toponym that replaced it, not always in the official toponyms
        table.integer('official_name_id');
        table.string('official_name');
        table.string('entity_type');
        table.double('latitude');
        table.double('longitude');
        table.integer('code_int'); // municipality code
        table.string('municipality');
        table.string('designation');
        table.date('decision_date');
        table.index('original_id');
        table.index('code_int');
    });
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(desofficializedTableName);
};
