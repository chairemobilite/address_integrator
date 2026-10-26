import type { ExpressionSpecification } from 'maplibre-gl';

/**
 * Line width growing with the zoom
 * @param z10 Width in pixels at zoom 10
 * @param z16 Width in pixels at zoom 16
 */
export const widthByZoom = (z10: number, z16: number): ExpressionSpecification => [
    'interpolate',
    ['exponential', 1.5],
    ['zoom'],
    10,
    z10,
    16,
    z16,
];
