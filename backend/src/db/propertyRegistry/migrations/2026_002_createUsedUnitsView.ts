import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE is not set');
}

const unitsTableName = process.env.DB_PROPERTY_REGISTRY_TABLE;
const viewName = 'pr_used_units';

/**
 * Property registry units used by the address validation, the others being considered missing from the property
 * registry. Same filter as the property registry layer of the Chaire Mobilité (QGIS): not ignored, not of the
 * excluded use codes, and with a building (value or flats) or a use of a built property. The units without
 * building, such as a building under construction, are left out: they get their address once the building is
 * assessed, in a next property registry.
 *
 * `is_ignored IS DISTINCT FROM true` rather than the equivalent `IS NOT TRUE` of QGIS: postgres_fdw does not send a
 * `IS [NOT] TRUE` test (`BooleanTest` node) to the remote server, and a condition left local on a foreign table (see
 * `linkRemote.sql`) prevents sending its joins to the remote server, the remote tables being then read row by row.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.raw(`
        CREATE VIEW ${viewName} AS
        SELECT * FROM ${unitsTableName} p
        WHERE p.is_ignored IS DISTINCT FROM true
            AND p.code_utilisation <> ALL (ARRAY[4215, 4111])
            AND (
                p.value_building IS NOT NULL AND p.value_building <> 0
                OR p.building_flats >= 1
                OR p.code_utilisation >= 1000 AND p.code_utilisation < 4500
                OR p.code_utilisation >= 4700 AND p.code_utilisation <= 7999
            )
    `);
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.raw(`DROP VIEW IF EXISTS ${viewName}`);
};
