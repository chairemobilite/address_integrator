import { describe, expect, test } from 'vitest';

import { osmStatusText, type OsmAddressStatus } from '../components/osmAddressStatus.js';

/** Differences of another OSM element with the address, without postal code */
const withoutPostcode = { osm_tags_manquants: ['addr:postcode'], addr_street: null };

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
            'Point OSM trop loin du point de l’adresse: à corriger ou confirmer (bâtiment way/2, à 8.5 m)',
        ],
        [
            'not in OSM, as a node',
            { osm: 'absente', ajout_osm: 'noeud' },
            'Absente: à ajouter comme nœud',
        ],
        [
            'not in OSM, in a building with an entrance',
            { osm: 'absente', ajout_osm: 'porte' },
            'Absente: à placer sur une entrée du bâtiment (iD)',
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
            'Plusieurs points OSM avec cette adresse, sans entrée: à corriger (node/6, way/7)',
        ],
        [
            'to complete',
            {
                osm: 'a_completer',
                osm_id: 'node/8',
                osm_type: 'node',
                distance_osm_m: 0.3,
                code_postal: 'G4T 6A8',
                ville: 'Cap-aux-Meules',
                osm_tags_manquants: ['addr:city'],
                osm_code_postal: 'G4T 6B5',
            },
            'À compléter: manque la ville Cap-aux-Meules; addr:postcode G4T 6B5 au lieu de G4T 6A8 (nœud node/8, à 0.3 m)',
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
            'Point OSM trop loin du point de l’adresse: à corriger ou confirmer (nœud node/9, à 3 m; manque le code postal)',
        ],
        [
            'every address tag missing',
            {
                osm: 'a_completer',
                osm_id: 'node/19',
                osm_type: 'node',
                distance_osm_m: 0.3,
                code_postal: 'G4T 3L8',
                ville: 'Fatima',
                ancienne_municipalite: 'Chomedey',
                osm_tags_manquants: ['addr:postcode', 'addr:city', 'addr:suburb'],
            },
            'À compléter: manque le code postal G4T 3L8, la ville Fatima, l’ancienne municipalité Chomedey (nœud node/19, à 0.3 m)',
        ],
        [
            'city missing, to choose by hand',
            {
                osm: 'a_completer',
                osm_id: 'node/20',
                osm_type: 'node',
                distance_osm_m: 0.3,
                ville: 'Fatima',
                ville_a_choisir: ['Cap-aux-Meules'],
                osm_tags_manquants: ['addr:city'],
            },
            'À compléter: manque la ville (nœud node/20, à 0.3 m)',
        ],
        [
            'accepted as it is by hand, without postcode',
            {
                osm: 'a_completer',
                osm_force: 'a_corriger',
                osm_id: 'node/21',
                osm_type: 'node',
                distance_osm_m: 65.8,
                code_postal: 'G4T 3L8',
                osm_tags_manquants: ['addr:postcode'],
            },
            'À compléter: manque le code postal G4T 3L8 (nœud node/21, à 65.8 m; accepté tel quel à la main)',
        ],
        [
            'city typo',
            {
                osm: 'a_completer',
                osm_id: 'node/10',
                osm_type: 'node',
                distance_osm_m: 0.1,
                ville: 'Cap-aux-Meules',
                osm_ville: 'Cap-aux-Meiles',
                osm_ville_corrigee: 'Cap-aux-Meules',
            },
            'À compléter: addr:city Cap-aux-Meiles: faute, Cap-aux-Meules (nœud node/10, à 0.1 m)',
        ],
        [
            'other city',
            {
                osm: 'a_completer',
                osm_id: 'node/11',
                osm_type: 'node',
                distance_osm_m: 0.1,
                ville: 'Cap-aux-Meules',
                osm_ville: 'Les Îles-de-la-Madeleine',
            },
            'À compléter: addr:city Les Îles-de-la-Madeleine au lieu de Cap-aux-Meules (nœud node/11, à 0.1 m)',
        ],
        [
            'other former municipality',
            {
                osm: 'a_completer',
                osm_id: 'node/18',
                osm_type: 'node',
                distance_osm_m: 0.1,
                ancienne_municipalite: 'Chomedey',
                osm_ancienne_municipalite: 'Pont-Viau',
            },
            'À compléter: addr:suburb Pont-Viau au lieu de Chomedey (nœud node/18, à 0.1 m)',
        ],
        [
            'borough missing',
            {
                osm: 'a_completer',
                osm_id: 'node/20',
                osm_type: 'node',
                distance_osm_m: 0.1,
                arrondissement: 'Lachine',
                osm_tags_manquants: ['addr:borough'],
            },
            'À compléter: manque l’arrondissement Lachine (nœud node/20, à 0.1 m)',
        ],
        [
            'other borough',
            {
                osm: 'a_completer',
                osm_id: 'node/20',
                osm_type: 'node',
                distance_osm_m: 0.1,
                arrondissement: 'Lachine',
                osm_arrondissement: 'Verdun',
            },
            'À compléter: addr:borough Verdun au lieu de Lachine (nœud node/20, à 0.1 m)',
        ],
        [
            'other doors to complete, not the point of interest',
            {
                osm: 'a_completer',
                osm_id: 'node/21',
                osm_type: 'node',
                osm_entree: true,
                distance_osm_m: 0.1,
                code_postal: 'H9X 1A1',
                ville: 'Montréal',
                arrondissement: 'Lachine',
                osm_autres_elements: [
                    { osm_id: 'node/22', osm_entree: true, ...withoutPostcode },
                    { osm_id: 'node/23', osm_entree: true, ...withoutPostcode },
                    {
                        osm_id: 'node/24',
                        osm_entree: true,
                        addr_street: null,
                        osm_tags_manquants: ['addr:borough'],
                        osm_ville: 'Lachine',
                    },
                    { osm_id: 'node/25', osm_entree: false, ...withoutPostcode },
                ],
            },
            'À compléter: 2 autres portes (node/22, node/23): manque le code postal H9X 1A1; autre porte node/24: manque l’arrondissement Lachine, addr:city Lachine au lieu de Montréal (entrée node/21, à 0.1 m)',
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
            'Présente (entrée node/12, à 8 m; accepté, rôle foncier à corriger)',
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
            'Nom de rue à corriger dans OSM: addr:street « Chemin du Quai » pour l’adresse, « Chemin du quai » pour la rue la plus proche (nœud node/15, à 0 m)',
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
            'À compléter: nom de rue à corriger: addr:street « Chemin des CHALETS » pour l’adresse, « Chemin des Chalets » pour la rue la plus proche (nœud node/16, à 1 m)',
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
                ville: 'Les Îles-de-la-Madeleine',
                osm_ville: 'Fatima',
            },
            'Présente (nœud node/13, à 1.5 m; accepté tel quel à la main; addr:city Fatima au lieu de Les Îles-de-la-Madeleine)',
        ],
        ['without status', {}, undefined],
    ])('%s', (_, status, expected) => {
        expect(osmStatusText(status)).toBe(expected);
    });
});
