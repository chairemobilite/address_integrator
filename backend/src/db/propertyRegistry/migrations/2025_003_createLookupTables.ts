import { Knex } from 'knex';

const prefix = process.env.DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX;

if (prefix === undefined) {
    throw new Error('env variable DB_PROPERTY_REGISTRY_TABLE_LOOKUPS_PREFIX is not set');
}

const tableNamePrefix = prefix ? `${prefix}_` : '';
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
    // Only create lookup tables if they don't exist (PR schema is setup separately in production)

    // Create dom_rejet table
    if (!(await knex.schema.hasTable(domRejetTableName))) {
        await knex.schema.createTable(domRejetTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_cl_imm_n_resd table
    if (!(await knex.schema.hasTable(codeClImmNResdTableName))) {
        await knex.schema.createTable(codeClImmNResdTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_cl_industrielle table
    if (!(await knex.schema.hasTable(codeClIndustrielleTableName))) {
        await knex.schema.createTable(codeClIndustrielleTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_generique_adresse table
    if (!(await knex.schema.hasTable(codeGeneriqueAdresseTableName))) {
        await knex.schema.createTable(codeGeneriqueAdresseTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_inscription table
    if (!(await knex.schema.hasTable(codeInscriptionTableName))) {
        await knex.schema.createTable(codeInscriptionTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_lien_adresse table
    if (!(await knex.schema.hasTable(codeLienAdresseTableName))) {
        await knex.schema.createTable(codeLienAdresseTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_lien_physique table
    if (!(await knex.schema.hasTable(codeLienPhysiqueTableName))) {
        await knex.schema.createTable(codeLienPhysiqueTableName, (table) => {
            table.smallint('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_orientation_adresse table
    if (!(await knex.schema.hasTable(codeOrientationAdresseTableName))) {
        await knex.schema.createTable(codeOrientationAdresseTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_partie_immeuble table
    if (!(await knex.schema.hasTable(codePartieImmeubleTableName))) {
        await knex.schema.createTable(codePartieImmeubleTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_statut table
    if (!(await knex.schema.hasTable(codeStatutTableName))) {
        await knex.schema.createTable(codeStatutTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_terrain_vague table
    if (!(await knex.schema.hasTable(codeTerrainVagueTableName))) {
        await knex.schema.createTable(codeTerrainVagueTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_zonage_agricole table
    if (!(await knex.schema.hasTable(codeZonageAgricoleTableName))) {
        await knex.schema.createTable(codeZonageAgricoleTableName, (table) => {
            table.string('code').primary();
            table.string('descriptio');
        });
    }

    // Create code_utilisation table
    if (!(await knex.schema.hasTable(codeUtilisationTableName))) {
        await knex.schema.createTable(codeUtilisationTableName, (table) => {
            table.smallint('code').primary();
            table.string('descriptio');
        });
    }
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
