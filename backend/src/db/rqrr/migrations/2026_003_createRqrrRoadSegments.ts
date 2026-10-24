import { Knex } from 'knex';
import { onUpdateTrigger } from '../../functions.js';

if (!process.env.DB_RQRR_TABLE_ROAD_SEGMENTS) {
    throw new Error('DB_RQRR_TABLE_ROAD_SEGMENTS is not set');
}

const tableName = process.env.DB_RQRR_TABLE_ROAD_SEGMENTS;

/**
 * Road segments of the Référentiel québécois du réseau routier (RQRR, MRNF). Only the geometry, the keys,
 * the odonym/municipality, traffic rule, speed limit and structure attributes are kept; column names follow the official
 * RQRR GPKG. Each segment
 * has a left and a right side, which differ when the segment is on a street name or municipality limit.
 *
 * Links with other sources:
 * - identifiant_unique_reseau_routier = RQA identifiant_reseau_routier
 * - seqodo_* = RQA seqodo (MRNF odonym key, not the Commission de toponymie odonym id)
 *
 * municipality_code_* are the integer forms of code_municipalite_*. geog is the 2D WGS84 line (source is
 * a 3D EPSG:4617 line).
 * @param knex Knex instance
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.increments('id').unique().notNullable().primary();
        table.string('identifiant_unique_reseau_routier').notNullable().unique();

        table.timestamp('date_diffusion_version');
        table.timestamp('date_creation');
        table.timestamp('date_modification');
        table.timestamp('date_fin');

        for (const side of ['gauche', 'droite']) {
            table.integer(`seqodo_${side}`).index();
            table.string(`odonyme_recompose_normal_${side}`).index();
            table.string(`discriminant_odonyme_${side}`);
            table.string(`odonyme_officiel_ctop_${side}`);
            table.integer(`renvoi_seqodo_${side}`);
            table.string(`code_municipalite_${side}`);
            table.string(`code_arrondissement_${side}`);
        }
        table.integer('municipality_code_gauche').index();
        table.integer('municipality_code_droite').index();

        table.integer('numero_route');
        table.string('classification_routiere');
        table.string('caracteristique_route');
        table.string('numero_route_chevauchant');
        // Traffic rules: sens_circulation is the one-way direction, interdiction_virage_* the turn restrictions
        table.string('sens_circulation');
        table.string('interdiction_virage_gauche');
        table.string('interdiction_virage_droite');

        // Speed limits (km/h)
        table.smallint('vitesse');
        table.smallint('vitesse_multiple');
        table.smallint('vitesse_horaire');

        // Structures (bridges, culverts, etc.), niveau_etagement_structure is the vertical level (like the OSM layer)
        table.string('indicateur_structure');
        table.string('numero_dossier_structure');
        table.string('nom_structure');
        table.string('nom_obstacle_structure');
        table.string('type_structure').index();
        table.float('longueur_structure_mm');
        table.integer('niveau_etagement_structure');

        table.specificType('geog', 'geography(LineString, 4326)');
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
