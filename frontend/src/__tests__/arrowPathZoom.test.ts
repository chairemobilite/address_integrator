import { describe, expect, test } from 'vitest';

import {
    arrowSpeedCssPixelsPerSecond,
    arrowZoomLevel,
    widthRatioForZoom,
} from '../map/customLayers/arrowPathZoom.js';

describe('widthRatioForZoom', () => {
    test.each([
        [5, 0.5],
        [10, 0.5],
        [11, 0.75],
        [12, 1],
        [18, 1],
    ])('zoom %d: %d', (zoom, expected) => {
        expect(widthRatioForZoom(zoom)).toBeCloseTo(expected);
    });
});

describe('arrowZoomLevel', () => {
    // Below zoom 12, the level stays until the arrows are 3 times denser on screen
    test.each([
        [14.5, 14],
        [12, 12],
        [11, 12],
        [10, 11],
        [5, 6],
    ])('zoom %d: level %d', (zoom, expected) => {
        expect(arrowZoomLevel(zoom)).toBe(expected);
    });
});

describe('arrowSpeedCssPixelsPerSecond', () => {
    // The speed is capped from zoom 20
    test.each([
        [12, 41.5],
        [16, 68.6],
        [20, 198.7],
        [24, 198.7],
    ])('zoom %d: %d px/s', (zoom, expected) => {
        expect(arrowSpeedCssPixelsPerSecond(zoom)).toBeCloseTo(expected, 1);
    });
});
