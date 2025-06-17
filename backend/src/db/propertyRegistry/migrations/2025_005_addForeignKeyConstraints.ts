import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE is not set');
}

if (process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_ADDRESSES is not set');
}

if (process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const tableName = process.env.DB_PROPERTY_REGISTRY_TABLE;
const addressesTableName = process.env.DB_PROPERTY_REGISTRY_TABLE_ADDRESSES;
// some lookups are not used in the modified property registry, so we don't need to create foreign key constraints for them
const tableNamePrefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX + '_';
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

export const up = async function (knex: Knex): Promise<void> {
    // Add foreign key constraint from role_foncier to code_utilisation
    await knex.schema.alterTable(tableName, (table) => {
        table.foreign('code_utilisation').references('code').inTable(codeUtilisationTableName);
    });

    // Add foreign key constraint from role_foncier to code_lien_physique
    await knex.schema.alterTable(tableName, (table) => {
        table.foreign('code_lien_physique').references('code').inTable(codeLienPhysiqueTableName);
    });

    // Add foreign key constraints from role_foncier_adresses to lookup tables
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.foreign('code_lien_adresse').references('code').inTable(codeLienAdresseTableName);
        table
            .foreign('code_orientation_adresse')
            .references('code')
            .inTable(codeOrientationAdresseTableName);
        table
            .foreign('code_generique_adresse')
            .references('code')
            .inTable(codeGeneriqueAdresseTableName);
    });

    // Add foreign key constraint from role_foncier_adresses to role_foncier
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.foreign('id_provinc').references('id_provinc').inTable(tableName);
    });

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
        CREATE TRIGGER tr_property_registry_update_geog
        BEFORE INSERT OR UPDATE OF geog ON ${tableName}
        FOR EACH ROW EXECUTE FUNCTION set_geog_changed_entrance_aligned_to_true();
    `);
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop trigger first
    await knex.raw(`DROP TRIGGER IF EXISTS tr_property_registry_update_geog ON ${tableName}`);
    await knex.raw('DROP FUNCTION IF EXISTS set_geog_changed_entrance_aligned_to_true()');

    // Drop foreign key constraints from role_foncier_adresses
    await knex.schema.alterTable(addressesTableName, (table) => {
        table.dropForeign(['id_provinc']);
        table.dropForeign(['code_lien_adresse']);
        table.dropForeign(['code_orientation_adresse']);
        table.dropForeign(['code_generique_adresse']);
    });

    // Drop foreign key constraints from role_foncier
    await knex.schema.alterTable(tableName, (table) => {
        table.dropForeign(['code_utilisation']);
        table.dropForeign(['code_lien_physique']);
    });
};
