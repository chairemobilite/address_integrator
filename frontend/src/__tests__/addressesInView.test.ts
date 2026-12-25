import { describe, expect, test } from 'vitest';
import type { FeatureCollection } from 'geojson';

import { addressesInView } from '../components/addressesInView.js';

/** Addresses at these points, loaded for the view `[-61.6, 47.5, -61.4, 47.7]` unless `bbox` is given */
const addressesAt = (
    points: [number, number][],
    bbox: FeatureCollection['bbox'] = [-61.6, 47.5, -61.4, 47.7]
): FeatureCollection => ({
    type: 'FeatureCollection',
    bbox,
    features: points.map((coordinates) => ({
        type: 'Feature',
        properties: {},
        geometry: { type: 'Point', coordinates },
    })),
});

describe('addressesInView', () => {
    test.each([
        { description: 'inside', point: [-61.5, 47.6] as [number, number], isInView: true },
        { description: 'on the edge', point: [-61.4, 47.7] as [number, number], isInView: true },
        { description: 'west', point: [-61.61, 47.6] as [number, number], isInView: false },
        { description: 'south', point: [-61.5, 47.49] as [number, number], isInView: false },
        { description: 'east', point: [-61.39, 47.6] as [number, number], isInView: false },
        { description: 'north', point: [-61.5, 47.71] as [number, number], isInView: false },
    ])('keeps the addresses shown on the map: $description', ({ point, isInView }) => {
        const addresses = addressesAt([point]);
        expect(addressesInView(addresses).features).toEqual(isInView ? addresses.features : []);
    });

    test('keeps none without the bounds of the view', () => {
        const addresses = { ...addressesAt([[-61.5, 47.6]]), bbox: undefined };
        expect(addressesInView(addresses).features).toEqual([]);
    });
});
