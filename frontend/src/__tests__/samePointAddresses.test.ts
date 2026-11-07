import { describe, expect, test } from 'vitest';
import type { Feature, FeatureCollection } from 'geojson';

import {
    combinedOnPoint,
    samePointAddresses,
    withPointLabels,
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
    const others = [
        { numero: 9, combinee: true },
        { numero: 7, combinee: false },
    ];
    test.each([
        ['combined, with the other combined ones', { numero: 7, combinee: true }, [7, 9]],
        ['not combined, alone', { numero: 7, combinee: false }, [7]],
        ['no address', undefined, []],
    ])('%s', (_, address, expected) => {
        expect(combinedOnPoint(address, others).map(({ numero }) => numero)).toEqual(expected);
    });
});

describe('withPointLabels', () => {
    test.each([
        ['range on one point', [address(37), address(35)], ['35, 37', '35, 37']],
        ['distinct points', [address(35), address(37, true, [-61.6, 47.6])], ['35', '37']],
        ['same label twice', [address(9), address(9)], ['9', '9']],
        ['numeric order', [address(10), address(9)], ['9, 10', '9, 10']],
    ])('%s', (_, features, expected) => {
        expect(
            withPointLabels({ type: 'FeatureCollection', features }).features.map(
                ({ properties }) => properties?.etiquette_point
            )
        ).toEqual(expected);
    });
});
