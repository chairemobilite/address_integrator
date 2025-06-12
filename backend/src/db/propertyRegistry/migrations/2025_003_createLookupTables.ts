import { Knex } from 'knex';

if (process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const tableNamePrefix = (process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX) + '_';
const domRejetTableName = tableNamePrefix + 'dom_rejet';
const codeClImmNResdTableName = tableNamePrefix + 'code_cl_imm_n_resd';
const codeClIndustrielleTableName = tableNamePrefix + 'code_cl_industrielle';
const codeGeneriqueAdresseTableName = tableNamePrefix + 'code_generique_adresse';
const codeInscriptionTableName = tableNamePrefix + 'code_inscription';
const codeLienAdresseTableName = tableNamePrefix + 'code_lien_adresse';
const codeLienPhysiqueTableName = tableNamePrefix + 'code_lien_physique';
const codeOrientationAdresseTableName = tableNamePrefix + 'code_orientation_adresse';
const codePartieImmeubleTableName = tableNamePrefix + 'code_partie_immeuble';
const codeStatutTableName = tableNamePrefix + 'code_statut';
const codeTerrainVagueTableName = tableNamePrefix + 'code_terrain_vague';
const codeZonageAgricoleTableName = tableNamePrefix + 'code_zonage_agricole';
const codeUtilisationTableName = tableNamePrefix + 'code_utilisation';

export const up = async function (knex: Knex): Promise<void> {
    // Create dom_rejet table
    await knex.schema.createTable(domRejetTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_cl_imm_n_resd table
    await knex.schema.createTable(codeClImmNResdTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_cl_industrielle table
    await knex.schema.createTable(codeClIndustrielleTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_generique_adresse table
    await knex.schema.createTable(codeGeneriqueAdresseTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_inscription table
    await knex.schema.createTable(codeInscriptionTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_lien_adresse table
    await knex.schema.createTable(codeLienAdresseTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_lien_physique table
    await knex.schema.createTable(codeLienPhysiqueTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_orientation_adresse table
    await knex.schema.createTable(codeOrientationAdresseTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_partie_immeuble table
    await knex.schema.createTable(codePartieImmeubleTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_statut table
    await knex.schema.createTable(codeStatutTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_terrain_vague table
    await knex.schema.createTable(codeTerrainVagueTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_zonage_agricole table
    await knex.schema.createTable(codeZonageAgricoleTableName, (table) => {
        table.string('code').primary();
        table.string('descriptio');
    });

    // Create code_utilisation table
    await knex.schema.createTable(codeUtilisationTableName, (table) => {
        table.smallint('code').primary();
        table.string('descriptio');
    });
};

export const down = async function (knex: Knex): Promise<void> {
    // Drop tables in reverse order to avoid foreign key constraint issues
    await knex.schema.dropTableIfExists(codeUtilisationTableName);
    await knex.schema.dropTableIfExists(codeZonageAgricoleTableName);
    await knex.schema.dropTableIfExists(codeTerrainVagueTableName);
    await knex.schema.dropTableIfExists(codeStatutTableName);
    await knex.schema.dropTableIfExists(codePartieImmeubleTableName);
    await knex.schema.dropTableIfExists(codeOrientationAdresseTableName);
    await knex.schema.dropTableIfExists(codeLienPhysiqueTableName);
    await knex.schema.dropTableIfExists(codeLienAdresseTableName);
    await knex.schema.dropTableIfExists(codeInscriptionTableName);
    await knex.schema.dropTableIfExists(codeGeneriqueAdresseTableName);
    await knex.schema.dropTableIfExists(codeClIndustrielleTableName);
    await knex.schema.dropTableIfExists(codeClImmNResdTableName);
    await knex.schema.dropTableIfExists(domRejetTableName);
}; 