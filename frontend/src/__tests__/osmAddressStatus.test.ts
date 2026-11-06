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
            'À corriger ou confirmer (bâtiment way/2, à 8.5 m)',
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
        ['without status', {}, undefined],
    ])('%s', (_, status, expected) => {
        expect(osmStatusText(status)).toBe(expected);
    });
});
