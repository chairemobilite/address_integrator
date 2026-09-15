import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_RQA_TABLE_ADDRESSES) {
    throw new Error('DB_RQA_TABLE_ADDRESSES is not set');
}

const tableName = process.env.DB_RQA_TABLE_ADDRESSES;

/**
 * Address-centric RQA flat file. Column names follow the official RQA GPKG
 * (Guide d'utilisation du RQA, MRNF v1.2). municipality_code is derived from
 * code_municipalite on import. geog is the 2D WGS84 point (source is EPSG:4617).
 *
 * String columns use Knex's default varchar(255). PostgreSQL stores the same
 * payload as a shorter limit; tight widths only reject later official values.
 * Unbounded fields use text.
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.string('identifiant_unique_adresse').notNullable().unique();

        table.timestamp('date_diffusion_version');
        table.timestamp('date_creation');
        table.timestamp('date_modification');
        table.timestamp('date_fin');

        table.integer('numero_municipal');
        table.string('numero_municipal_suffixe');
        table.string('numero_unite');
        table.string('type_unite');
        table.string('code_postal').index();

        table.integer('seqodo').index();
        table.string('generique_odonyme');
        table.string('particule_odonyme');
        table.string('specifique_odonyme');
        table.string('point_cardinal_odonyme');
        table.string('odonyme_recompose_normal').index();
        table.string('odonyme_recompose_court');
        table.string('odonyme_recompose_long');
        table.string('odonyme_recompose_tri');
        table.string('odonyme_specifique_tri');
        table.string('discriminant_odonyme');
        table.string('odonyme_officiel_ctop');
        table.integer('renvoi_seqodo');
        table.string('renvoi_specifique_odonyme');

        table.text('adresse_formatee');
        table.string('qualite_positionnement_geometrique');
        table.string('etat').index();
        table.string('code_utilisation');
        table.string('categorie');
        table.integer('nombre_unite');
        table.text('numero_lot');
        table.string('matricule_unite_evaluation');
        table.integer('nosqnocivq');
        table.string('caracteristique_adresse');

        table.string('code_region_administrative');
        table.string('nom_region_administrative');
        table.string('code_mrc');
        table.string('nom_mrc');
        table.string('code_municipalite');
        table.string('nom_municipalite');
        table.string('nom_municipalite_complet');
        table.string('code_arrondissement');
        table.string('nom_arrondissement');
        table.string('code_communaute_metropolitaine');
        table.string('nom_communaute_metropolitaine');

        table.string('identifiant_reseau_routier').index();
        table.string('cote_route');
        table.double('longitude');
        table.double('latitude');

        // Integer form of code_municipalite, used by street validation
        table.integer('municipality_code').index();

        table.specificType('geog', 'geography(Point, 4326)');
        table.index('geog', undefined, 'GIST');

        table.timestamp('created_at').defaultTo(knex.raw('NOW()'));
        table.timestamp('updated_at');
    });

    return knex.raw(onUpdateTrigger(tableName));
};

/**
 * @param knex Knex instance
 */
export const down = async function (knex: Knex): Promise<void> {
    return knex.schema.dropTable(tableName);
};
