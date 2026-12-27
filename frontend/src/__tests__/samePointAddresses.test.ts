import { describe, expect, test } from 'vitest';
import type { Feature, FeatureCollection } from 'geojson';

import {
    combinedOnPoint,
    isSameAddress,
    otherUnitIds,
    samePointAddresses,
    withPointProperties,
} from '../components/samePointAddresses.js';

/** Address of the unit 1 with this civic number, combined or not, at these coordinates */
const address = (numero: number, combinee = true, coordinates = [-61.5, 47.6]): Feature => ({
    type: 'Feature',
    properties: { id_provinc: '1', numero, etiquette: String(numero), combinee },
    geometry: { type: 'Point', coordinates },
});

const view: FeatureCollection = {
    type: 'FeatureCollection',
    features: [address(7), address(9), address(7, false), address(11, true, [-61.6, 47.6])],
};

describe('isSameAddress', () => {
    /** RQA address without property registry address in the map view: without unit */
    const rqaAddress: Feature = {
        ...address(246, false),
        properties: {
            id_provinc: null,
            identifiant_unique_adresse: 'a1',
            numero: 246,
            etiquette: '2-246',
            odonyme: 'Chemin des Caps',
            combinee: false,
        },
    };
    /** The same address clicked on the map: without the properties without value */
    const clickedRqaAddress = {
        identifiant_unique_adresse: 'a1',
        numero: 246,
        etiquette: '2-246',
        odonyme: 'Chemin des Caps',
        combinee: false,
    };
    test.each([
        {
            description: 'same properties',
            clicked: { ...clickedRqaAddress, id_provinc: null },
            expected: true,
        },
        {
            description: 'property without value missing when clicked on the map',
            clicked: clickedRqaAddress,
            expected: true,
        },
        {
            description: 'other label',
            clicked: { ...clickedRqaAddress, etiquette: '3-246' },
            expected: false,
        },
        {
            description: 'same civic number and label on another street',
            clicked: { ...clickedRqaAddress, odonyme: 'Chemin de la Pointe-Basse' },
            expected: false,
        },
        {
            description: 'other RQA address with the same civic number, label and street',
            clicked: { ...clickedRqaAddress, identifiant_unique_adresse: 'a2' },
            expected: false,
        },
    ])('$description', ({ clicked, expected }) => {
        expect(isSameAddress(rqaAddress, clicked)).toBe(expected);
    });
});

describe('samePointAddresses', () => {
    test.each([
        ['other civic numbers and the range on the point', address(7), [9, 7]],
        ['the range', address(7, false), [7, 9]],
        ['alone on its point', address(11, true, [-61.6, 47.6]), []],
        ['not in the view', address(13), []],
    ])('%s', (_, clicked, expected) => {
        expect(
            samePointAddresses(view, clicked.properties ?? {}).map(({ numero }) => numero)
        ).toEqual(expected);
    });
});

describe('combinedOnPoint', () => {
    const odonyme = 'Rue les Pins';
    const others = [
        { numero: 9, odonyme, combinee: true },
        { numero: 7, odonyme, combinee: false },
        { numero: 355, odonyme: 'Rue les Érables', combinee: true },
    ];
    test.each([
        [
            'combined, with the other combined ones of its street',
            { numero: 7, odonyme, combinee: true },
            [7, 9],
        ],
        ['not combined, alone', { numero: 7, odonyme, combinee: false }, [7]],
        ['no address', undefined, []],
    ])('%s', (_, address, expected) => {
        expect(combinedOnPoint(address, others).map(({ numero }) => numero)).toEqual(expected);
    });
});

describe('otherUnitIds', () => {
    /** Address not combined with this RQA id, civic number, street and reason */
    const unit = (
        id: string,
        numero = 246,
        odonyme = 'Chemin Principal',
        raison = 'not_in_pr'
    ) => ({ identifiant_unique_adresse: id, numero, odonyme, raison });
    test.each([
        {
            description: 'the other units of the civic number',
            samePoint: [unit('1'), unit('2')],
            expected: ['1', '2'],
        },
        {
            description: 'not another civic number',
            samePoint: [unit('1'), unit('2', 248)],
            expected: ['1'],
        },
        {
            description: 'not another street',
            samePoint: [unit('1', 246, 'Chemin Jerry')],
            expected: [],
        },
        {
            description: 'not an address not combined for another reason',
            samePoint: [unit('1', 246, 'Chemin Principal', 'range')],
            expected: [],
        },
        { description: 'alone on its point', samePoint: [], expected: [] },
    ])('$description', ({ samePoint, expected }) => {
        expect(otherUnitIds(unit('0'), samePoint)).toEqual(expected);
    });
});

describe('withPointProperties', () => {
    /** Address with this civic number and OSM status, on the first point or at these coordinates */
    const withStatus = (numero: number, osm?: string, coordinates?: number[]): Feature => {
        const feature = address(numero, true, coordinates);
        return { ...feature, properties: { ...feature.properties, osm } };
    };
    test.each([
        [
            'range on one point',
            [withStatus(37, 'presente'), withStatus(35, 'presente')],
            ['35, 37', '35, 37'],
            ['presente', 'presente'],
        ],
        [
            'worst status of the point',
            [withStatus(47, 'a_corriger'), withStatus(51, 'doublon_osm')],
            ['47, 51', '47, 51'],
            ['doublon_osm', 'doublon_osm'],
        ],
        [
            'distinct points',
            [withStatus(35, 'presente'), withStatus(37, 'absente', [-61.6, 47.6])],
            ['35', '37'],
            ['presente', 'absente'],
        ],
        ['same label twice', [withStatus(9), withStatus(9)], ['9', '9'], [undefined, undefined]],
        [
            'numeric order',
            [withStatus(10, 'presente'), withStatus(9, 'a_completer')],
            ['9, 10', '9, 10'],
            ['a_completer', 'a_completer'],
        ],
    ])('%s', (_, features, labels, statuses) => {
        const points = withPointProperties({ type: 'FeatureCollection', features }).features;
        expect(points.map(({ properties }) => properties?.etiquette_point)).toEqual(labels);
        expect(points.map(({ properties }) => properties?.osm_point)).toEqual(statuses);
    });
});
