import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE is not set');
}

if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

const prefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX;
if (prefix === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const tableName = process.env.DB_PROPERTY_REGISTRY_TABLE;
const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
// some lookups are not used in the modified property registry, so we don't need to create foreign key constraints for them
const tableNamePrefix = prefix ? `${prefix}_` : '';
//const domRejetTableName = tableNamePrefix + 'dom_rejet';
//const codeClImmNResdTableName = tableNamePrefix + 'code_cl_imm_n_resd';
//const codeClIndustrielleTableName = tableNamePrefix + 'code_cl_industrielle';
const codeGeneriqueAdresseTableName = tableNamePrefix + 'code_generique_adresse';
//const codeInscriptionTableName = tableNamePrefix + 'code_inscription';
const codeLienAdresseTableName = tableNamePrefix + 'code_lien_adresse';
const codeLienPhysiqueTableName = tableNamePrefix + 'code_lien_physique';
const codeOrientationAdresseTableName = tableNamePrefix + 'code_orientation_adresse';
//const codePartieImmeubleTableName = tableNamePrefix + 'code_partie_immeuble';
//const codeStatutTableName = tableNamePrefix + 'code_statut';
//const codeTerrainVagueTableName = tableNamePrefix + 'code_terrain_vague';
//const codeZonageAgricoleTableName = tableNamePrefix + 'code_zonage_agricole';
const codeUtilisationTableName = tableNamePrefix + 'code_utilisation';

/**
 * Add a foreign key unless the column already has one (schemas loaded from a
 * property registry dump already define most of them, under other names).
 * @param {Knex} knex
 * @param {string} table Referencing table
 * @param {string} column Referencing column
 * @param {string} refTable Referenced table
 * @param {string} refColumn Referenced column
 */
const addForeignKeyIfMissing = async (
    knex: Knex,
    table: string,
    column: string,
    refTable: string,
    refColumn: string
): Promise<void> => {
    const existing = await knex.raw(
        `SELECT 1 FROM pg_constraint c
         JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = ANY (c.conkey)
         WHERE c.contype = 'f' AND c.conrelid = ?::regclass AND a.attname = ?`,
        [table, column]
    );
    if (existing.rows.length > 0) {
        return;
    }
    await knex.schema.alterTable(table, (t) => {
        t.foreign(column).references(refColumn).inTable(refTable);
    });
};

export const up = async function (knex: Knex): Promise<void> {
    // Dumps define the code_lien_physique lookup code as varchar, while the referencing column is smallint
    await knex.raw(
        `ALTER TABLE ${codeLienPhysiqueTableName} ALTER COLUMN code TYPE smallint USING code::smallint`
    );

    await addForeignKeyIfMissing(
        knex,
        tableName,
        'code_utilisation',
        codeUtilisationTableName,
        'code'
    );
    await addForeignKeyIfMissing(
        knex,
        tableName,
        'code_lien_physique',
        codeLienPhysiqueTableName,
        'code'
    );
    await addForeignKeyIfMissing(
        knex,
        addressesTableName,
        'code_lien_adresse',
        codeLienAdresseTableName,
        'code'
    );
    await addForeignKeyIfMissing(
        knex,
        addressesTableName,
        'code_orientation_adresse',
        codeOrientationAdresseTableName,
        'code'
    );
    await addForeignKeyIfMissing(
        knex,
        addressesTableName,
        'code_generique_adresse',
        codeGeneriqueAdresseTableName,
        'code'
    );
    await addForeignKeyIfMissing(knex, addressesTableName, 'id_provinc', tableName, 'id_provinc');

    // Create trigger function for geog changes (this is from the original schema)
    await knex.raw(`
        CREATE OR REPLACE FUNCTION set_geog_changed_entrance_aligned_to_true()
        RETURNS TRIGGER
        LANGUAGE plpgsql
        AS $$
        BEGIN
            NEW.geog_changed_entrance_aligned = true;
            RETURN NEW;
        END;
        $$;
    `);

    // Create trigger on role_foncier for geog changes
    await knex.raw(`
        CREATE OR REPLACE TRIGGER tr_property_registry_update_geog
        BEFORE INSERT OR UPDATE OF geog ON ${tableName}
        FOR EACH ROW EXECUTE FUNCTION set_geog_changed_entrance_aligned_to_true();
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop trigger first
    await knex.raw(`DROP TRIGGER IF EXISTS tr_property_registry_update_geog ON ${tableName}`);
    await knex.raw('DROP FUNCTION IF EXISTS set_geog_changed_entrance_aligned_to_true()');

    // Drop foreign key constraints from role_foncier_adresses
    // IF EXISTS: up skips foreign keys already defined by a dump, under other names
    for (const column of [
        'id_provinc',
        'code_lien_adresse',
        'code_orientation_adresse',
        'code_generique_adresse',
    ]) {
        await knex.raw(
            `ALTER TABLE ${addressesTableName} DROP CONSTRAINT IF EXISTS ${addressesTableName}_${column}_foreign`
        );
    }

    // Drop foreign key constraints from role_foncier
    for (const column of ['code_utilisation', 'code_lien_physique']) {
        await knex.raw(
            `ALTER TABLE ${tableName} DROP CONSTRAINT IF EXISTS ${tableName}_${column}_foreign`
        );
    }
};
