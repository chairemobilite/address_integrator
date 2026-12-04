import { describe, expect, test } from 'vitest';

import { flaggedFeatures } from '../map/flaggedFeatures.js';

describe('flaggedFeatures', () => {
    test('the features whose id is listed get the property true, the others false', () => {
        const geometry = { type: 'Point' as const, coordinates: [0, 0] };
        const collection = {
            type: 'FeatureCollection' as const,
            features: [
                { type: 'Feature' as const, id: 1, geometry, properties: { name: 'A' } },
                { type: 'Feature' as const, id: 2, geometry, properties: null },
            ],
        };
        expect(flaggedFeatures(collection, [2, 3], 'differing').features).toEqual([
            { type: 'Feature', id: 1, geometry, properties: { name: 'A', differing: false } },
            { type: 'Feature', id: 2, geometry, properties: { differing: true } },
        ]);
    });
});
