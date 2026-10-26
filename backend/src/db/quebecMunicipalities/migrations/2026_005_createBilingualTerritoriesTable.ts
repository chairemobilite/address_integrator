import { Knex } from 'knex';

if (!process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES) {
    throw new Error('DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES is not set');
}

const tableName = process.env.DB_QUEBEC_MUNICIPALITIES_TABLE_TERRITOIRES_BILINGUES;

/**
 * [code, name] of the territories of the article 29.1 list (October 2026):
 * https://toponymie.gouv.qc.ca/ct/toponymie-municipale/municipalites-arrondissements/article-29-1.aspx
 * Homonyms were told apart by their designation in the list. The codes are those of the code columns
 * of the municipalites and arrondissements tables, and the geographic_code of the mrcs table.
 */
const MUNICIPALITIES: [string, string][] = [
    ['01042', 'Grosse-Île'],
    ['05010', 'Shigawake'],
    ['05020', 'Hope Town'],
    ['05040', 'New Carlisle'],
    ['05077', 'Cascapédia–Saint-Jules'],
    ['06025', 'Escuminac'],
    ['06035', 'Ristigouche-Sud-Est'],
    ['41037', 'Newport'],
    ['41070', 'Bury'],
    ['42078', 'Ulverton'],
    ['45008', 'Stanstead (Ville)'],
    ['45020', 'Ogden'],
    ['45025', 'Stanstead (Municipalité de canton)'],
    ['45030', 'Potton'],
    ['45035', "Ayer's Cliff"],
    ['45043', 'Hatley (Municipalité de canton)'],
    ['45050', 'North Hatley'],
    ['45055', 'Hatley (Municipalité)'],
    ['45095', 'Bolton-Est'],
    ['46045', 'Stanbridge East'],
    ['46058', 'Sutton'],
    ['46065', 'Bolton-Ouest'],
    ['46070', 'Brome'],
    ['46075', 'Lac-Brome'],
    ['56010', 'Clarenceville'],
    ['56015', 'Noyan'],
    ['57030', 'Otterburn Park'],
    ['66032', 'Westmount'],
    ['66047', 'Montréal-Ouest'],
    ['66058', 'Côte-Saint-Luc'],
    ['66062', 'Hampstead'],
    ['66072', 'Mont-Royal'],
    ['66087', 'Dorval'],
    ['66092', "L'Île-Dorval"],
    ['66097', 'Pointe-Claire'],
    ['66102', 'Kirkland'],
    ['66107', 'Beaconsfield'],
    ['66112', "Baie-D'Urfé"],
    ['66127', 'Senneville'],
    ['66142', 'Dollard-des-Ormeaux'],
    ['68015', 'Hemmingford'],
    ['69005', 'Havelock'],
    ['69030', 'Très-Saint-Sacrement'],
    ['69045', 'Hinchinbrooke'],
    ['69050', 'Elgin'],
    ['69075', 'Dundee'],
    ['71070', 'Pincourt'],
    ['71095', "L'Île-Cadieux"],
    ['71100', 'Hudson'],
    ['73020', 'Rosemère'],
    ['76025', 'Gore'],
    ['76030', 'Mille-Isles'],
    ['76035', 'Wentworth'],
    ['76065', 'Harrington'],
    ['77050', 'Morin-Heights'],
    ['78050', 'Barkmere'],
    ['78060', 'Arundel'],
    ['78127', 'Lac-Tremblant-Nord'],
    ['80065', 'Mayo'],
    ['80085', 'Mulgrave-et-Derry'],
    ['82025', 'Chelsea'],
    ['82030', 'Pontiac'],
    ['83010', 'Low'],
    ['83015', 'Kazabazua'],
    ['84005', 'Bristol'],
    ['84010', 'Shawville'],
    ['84015', 'Clarendon'],
    ['84020', 'Portage-du-Fort'],
    ['84025', 'Bryson'],
    ['84030', "Campbell's Bay"],
    ['84040', 'Litchfield'],
    ['84045', 'Thorne'],
    ['84050', 'Alleyn-et-Cawood'],
    ['84055', 'Otter Lake'],
    ['84070', 'Waltham'],
    ['84082', "L'Isle-aux-Allumettes"],
    ['84090', 'Chichester'],
    ['84095', 'Sheenboro'],
    ['84100', 'Rapides-des-Joachims'],
    ['98005', 'Blanc-Sablon'],
    ['98010', 'Bonne-Espérance'],
    ['98012', 'Saint-Augustin'],
    ['98014', 'Gros-Mécatina'],
    ['98015', 'Côte-Nord-du-Golfe-du-Saint-Laurent'],
];
const ARRONDISSEMENTS: [string, string][] = [
    ['REB03', 'Lennoxville (Sherbrooke)'],
    ['REC01', 'MacNider (Métis-sur-Mer)'],
    ['REG02', 'Grenville (Grenville-sur-la-Rouge)'],
    ['REL03', 'Greenfield Park (Longueuil)'],
    ['REM31', 'Pierrefonds-Roxboro (Montréal)'],
];
const MRCS: [string, string][] = [
    ['84', 'Pontiac'],
    ['982', 'Le Golfe-du-Saint-Laurent'],
];

/**
 * Territories that may display their place names in French and in another language, under article 29.1 of the
 * Charte de la langue française: their streets may get `name:fr` and `name:en` (see Methodology-StreetNames.md).
 * The list is stored in its own table, filled here, so it does not depend on the boundaries import, which
 * recreates the territories of each yearly schema.
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const up = async function (knex: Knex): Promise<void> {
    await knex.schema.createTable(tableName, (table) => {
        table.increments('id').primary();
        table.enu('territory_type', ['municipalite', 'arrondissement', 'mrc']).notNullable();
        table.string('code').notNullable();
        table.string('name').notNullable();
        table.unique(['territory_type', 'code']);
    });
    const rows = (territoryType: string, territories: [string, string][]) =>
        territories.map(([code, name]) => ({ territory_type: territoryType, code, name }));
    await knex(tableName).insert([
        ...rows('municipalite', MUNICIPALITIES),
        ...rows('arrondissement', ARRONDISSEMENTS),
        ...rows('mrc', MRCS),
    ]);
};

/**
 * @param { import("knex").Knex } knex
 * @returns { Promise<void> }
 */
export const down = async function (knex: Knex): Promise<void> {
    await knex.schema.dropTable(tableName);
};
