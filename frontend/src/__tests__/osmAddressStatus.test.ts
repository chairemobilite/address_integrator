import { describe, expect, test } from 'vitest';

import { osmStatusText, type OsmAddressStatus } from '../components/osmAddressStatus.js';

describe('osmStatusText', () => {
    test.each<[string, OsmAddressStatus, string | undefined]>([
        [
            'within 1 m',
            { osm: 'presente', osm_id: 'node/1', osm_type: 'node', distance_osm_m: 0.4 },
            'Présente (nœud node/1, à 0.4 m)',
        ],
        [
            'farther, at the building center',
            { osm: 'a_corriger', osm_id: 'way/2', osm_type: 'way', distance_osm_m: 8.5 },
            'Point OSM trop loin du point de l’adresse : à corriger ou confirmer (bâtiment way/2, à 8.5 m)',
        ],
        [
            'not in OSM, as a node',
            { osm: 'absente', ajout_osm: 'noeud' },
            'Absente : à ajouter comme nœud',
        ],
        [
            'not in OSM, in a building with an entrance',
            { osm: 'absente', ajout_osm: 'porte' },
            'Absente : à placer sur une entrée du bâtiment (iD)',
        ],
        [
            'on another section',
            { osm: 'autre_section', osm_id: 'node/3', osm_type: 'node', distance_osm_m: 6 },
            'Sur une autre section de la rue, à vérifier (nœud node/3, à 6 m)',
        ],
        ['street to validate first', { osm: 'rue_a_valider' }, 'Rue à valider avant l’adresse'],
        [
            'on an entrance',
            {
                osm: 'presente',
                osm_id: 'node/5',
                osm_type: 'node',
                osm_entree: true,
                distance_osm_m: 0.2,
            },
            'Présente (entrée node/5, à 0.2 m)',
        ],
        [
            'on several points without entrance',
            { osm: 'doublon_osm', osm_doublons: ['node/6', 'way/7'] },
            'Plusieurs points OSM avec cette adresse, sans entrée : à corriger (node/6, way/7)',
        ],
        [
            'to complete',
            {
                osm: 'a_completer',
                osm_id: 'node/8',
                osm_type: 'node',
                distance_osm_m: 0.3,
                code_postal: 'G4T 6A8',
                osm_tags_manquants: ['addr:city'],
                osm_code_postal: 'G4T 6B5',
            },
            'À compléter (nœud node/8, à 0.3 m ; manque addr:city ; addr:postcode G4T 6B5 au lieu de G4T 6A8)',
        ],
        [
            'farther, without postcode',
            {
                osm: 'a_corriger',
                osm_id: 'node/9',
                osm_type: 'node',
                distance_osm_m: 3,
                osm_tags_manquants: ['addr:postcode'],
            },
            'Point OSM trop loin du point de l’adresse : à corriger ou confirmer (nœud node/9, à 3 m ; manque addr:postcode)',
        ],
        [
            'city typo',
            {
                osm: 'a_completer',
                osm_id: 'node/10',
                osm_type: 'node',
                distance_osm_m: 0.1,
                villes: ['Les Îles-de-la-Madeleine', 'Cap-aux-Meules'],
                osm_ville: 'Cap-aux-Meiles',
                osm_ville_corrigee: 'Cap-aux-Meules',
            },
            'À compléter (nœud node/10, à 0.1 m ; addr:city Cap-aux-Meiles : faute, Cap-aux-Meules)',
        ],
        [
            'other city',
            {
                osm: 'a_completer',
                osm_id: 'node/11',
                osm_type: 'node',
                distance_osm_m: 0.1,
                villes: ['Les Îles-de-la-Madeleine', 'Cap-aux-Meules'],
                osm_ville: 'Les Îles-de-la-Madeleine',
            },
            'À compléter (nœud node/11, à 0.1 m ; addr:city Les Îles-de-la-Madeleine au lieu de Cap-aux-Meules)',
        ],
        [
            'other city, several Canada Post names',
            {
                osm: 'a_completer',
                osm_id: 'node/11',
                osm_type: 'node',
                distance_osm_m: 0.1,
                villes: ['Les Îles-de-la-Madeleine', 'Cap-aux-Meules', 'Fatima'],
                osm_ville: 'Grosse-Île',
            },
            'À compléter (nœud node/11, à 0.1 m ; addr:city Grosse-Île au lieu de Les Îles-de-la-Madeleine ou Cap-aux-Meules ou Fatima)',
        ],
        [
            'accepted by hand',
            {
                osm: 'presente',
                osm_id: 'node/12',
                osm_type: 'node',
                osm_entree: true,
                distance_osm_m: 8,
                osm_accepte: 'node/12',
            },
            'Présente (entrée node/12, à 8 m ; accepté, rôle foncier à corriger)',
        ],
        [
            'closest OSM street named in another case',
            {
                osm: 'autre_section',
                osm_id: 'node/15',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                osm_nom_rue_different: { addr_street: 'Chemin du Quai', rue: 'Chemin du quai' },
            },
            'Nom de rue à corriger dans OSM : addr:street « Chemin du Quai » pour l’adresse, « Chemin du quai » pour la rue la plus proche (nœud node/15, à 0 m)',
        ],
        [
            'on its point, closest OSM street named in another case',
            {
                osm: 'a_completer',
                osm_id: 'node/16',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 1,
                osm_nom_rue_different: {
                    addr_street: 'Chemin des CHALETS',
                    rue: 'Chemin des Chalets',
                },
            },
            'À compléter (nœud node/16, à 1 m ; nom de rue à corriger : addr:street « Chemin des CHALETS » pour l’adresse, « Chemin des Chalets » pour la rue la plus proche)',
        ],
        [
            'units missing in OSM',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                osm_unites_manquantes: ['1', '2'],
            },
            'À compléter (nœud node/14, à 0 m ; manque addr:flats 1;2)',
        ],
        [
            'every unit missing in OSM, with the address without unit',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                unites: '1, 2',
                sans_unite: true,
                osm_unites_manquantes: ['1', '2'],
            },
            'À compléter (nœud node/14, à 0 m ; manque addr:flats ;1;2)',
        ],
        [
            'a unit missing in OSM, with the address without unit',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                unites: '1, 2',
                sans_unite: true,
                osm_unites_manquantes: ['2'],
            },
            'À compléter (nœud node/14, à 0 m ; manque addr:flats 2)',
        ],
        [
            'address without unit missing in OSM',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                unites: '1, 2',
                sans_unite: true,
                osm_unites_avec_sans_unite: ';1;2',
            },
            'À compléter (nœud node/14, à 0 m ; manque l’adresse sans unité : addr:flats ;1;2)',
        ],
        [
            'address without unit missing in OSM, list too long for one tag',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                sans_unite: true,
                osm_unites_avec_sans_unite: `;${Array.from({ length: 100 }, (_, index) => `L${100 + index}`).join(';')}`,
            },
            'À compléter (nœud node/14, à 0 m ; manque l’adresse sans unité : « ; » au début de addr:flats)',
        ],
        [
            'units missing in OSM, too many for one tag',
            {
                osm: 'a_completer',
                osm_id: 'node/14',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 0,
                osm_unites_manquantes: Array.from({ length: 100 }, (_, index) => `L${100 + index}`),
            },
            'À compléter (nœud node/14, à 0 m ; manque 100 unités dans addr:flats)',
        ],
        [
            'accepted as it is by hand',
            {
                osm: 'presente',
                osm_force: 'a_completer',
                osm_id: 'node/13',
                osm_type: 'node',
                osm_entree: false,
                distance_osm_m: 1.5,
                villes: ['Les Îles-de-la-Madeleine'],
                osm_ville: 'Fatima',
            },
            'Présente (nœud node/13, à 1.5 m ; accepté tel quel à la main ; addr:city Fatima au lieu de Les Îles-de-la-Madeleine)',
        ],
        ['without status', {}, undefined],
    ])('%s', (_, status, expected) => {
        expect(osmStatusText(status)).toBe(expected);
    });
});
