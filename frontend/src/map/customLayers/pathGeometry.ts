/*
 * Copyright Polytechnique Montreal and contributors
 *
 * This file is licensed under the MIT License.
 * License text available at https://opensource.org/licenses/MIT
 */

/**
 * Preparation of the paths for `AnimatedArrowPathLayer`, on the CPU: the GeoJSON LineStrings are
 * converted to the arrays the GPU reads, one entry per segment. This runs when the data or the
 * integer zoom changes, not at every frame.
 *
 * A segment is the straight line between 2 consecutive points of a LineString (the geometric
 * term, not a transit path segment between 2 nodes).
 */
import type { Feature, LineString, Position } from 'geojson';
import { MercatorCoordinate } from 'maplibre-gl';
import {
    bbox as turfBbox,
    lineString as turfLineString,
    multiPoint as turfMultiPoint,
    simplify as turfSimplify,
} from '@turf/turf';

/** MapLibre tile size: one Mercator unit is 512 pixels at zoom 0 */
const TILE_SIZE = 512;
/** Consecutive points closer than this, in Mercator units (about 4 cm at the equator), are merged */
const MIN_SEGMENT_LENGTH = 1e-9;
/** Fallback color for paths without a valid `color` property */
const DEFAULT_COLOR_HEX = '#808080';

/**
 * Convert a `#rrggbb` or `#rrggbbaa` color to [r, g, b, a], 0-255. Replaces `hexToRgbArray` of chaire-lib-common,
 * which also accepts the short hex and rgb(a) formats, but not `#rrggbbaa`.
 * @param color Color to convert, `defaultColor` when it is not a `#rrggbb` or `#rrggbbaa` color
 * @param defaultColor `#rrggbb` color
 */
const hexToRgbArray = (color: unknown, defaultColor: string): [number, number, number, number] => {
    const hex =
        typeof color === 'string' && /^#([0-9a-f]{6}|[0-9a-f]{8})$/i.test(color)
            ? color
            : defaultColor;
    const alpha = hex.length === 9 ? parseInt(hex.slice(7, 9), 16) : 255;
    return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).concat(alpha) as [
        number,
        number,
        number,
        number,
    ];
};
/**
 * Floats per segment in `PathInstances.segments`: previous point x, y, start x, y, end x, y,
 * next point x, y, distances of the start and end from the path start, and 1 when the path has
 * arrows, 0 when it has a darker plain color instead
 */
export const SEGMENT_FLOATS = 11;

/**
 * The segments of all the paths to draw, as typed arrays ready to copy in the GPU buffers.
 * A single object holds every segment: each one is an instance of the instanced draw call (see
 * `AnimatedArrowPathLayer`).
 */
export type PathInstances = {
    /**
     * Mercator origin of the coordinates, kept in float64: the center of the bounding box of all
     * the points. Float32 Mercator coordinates have a resolution of about 2 m, so coordinates are
     * stored relative to this origin, and the error grows with the distance to it: about 1 mm for
     * a 50 km network, 6 cm for the province of Quebec, 30 cm for paths in both Alaska and
     * Antarctica, which is 4 pixels at zoom 20.
     */
    origin: [number, number];
    /**
     * `SEGMENT_FLOATS` values per segment: Mercator previous point, start, end and next point,
     * relative to `origin`, then the distances from the start of its path to the segment start and
     * end, along the path before simplification, in pixels at zoom 0, then the arrows flag. The previous point of the
     * first segment is its start, and the next point of the last segment is its end: there is no
     * join at the ends of the path.
     */
    segments: Float32Array;
    /** [r, g, b, a] of each segment, 0-255 */
    colors: Uint8Array;
    /** Number of segments */
    count: number;
};

/** Whether a feature is a GeoJSON LineString feature. Replaces the geojson-validation checks of chaire-lib. */
const isLineStringFeature = (feature: Feature): feature is Feature<LineString> =>
    feature.geometry?.type === 'LineString' && Array.isArray(feature.geometry.coordinates);

/**
 * Convert to Mercator and drop the points at the same place as the previous one. The segment
 * between 2 such points has no length, so no direction to draw the line and its joins.
 * @param coordinates [longitude, latitude] of the LineString
 * @returns Points as [x, y, distance from the first point], in Mercator units
 */
const toDistinctMercatorPoints = (coordinates: Position[]): Position[] => {
    const points: Position[] = [];
    for (const [lng, lat] of coordinates) {
        const { x, y } = MercatorCoordinate.fromLngLat([lng, lat]);
        const previous = points[points.length - 1];
        if (previous === undefined) {
            points.push([x, y, 0]);
            continue;
        }
        const length = Math.hypot(x - previous[0], y - previous[1]);
        if (length >= MIN_SEGMENT_LENGTH) {
            points.push([x, y, previous[2] + length]);
        }
    }
    return points;
};

/**
 * Remove the details smaller than the tolerance (Douglas-Peucker). The kept points are the input
 * arrays, so they keep their distance along the original path.
 */
const simplifyPoints = (points: Position[], toleranceMercator: number): Position[] => {
    if (toleranceMercator <= 0 || points.length <= 2) {
        return points;
    }
    return turfSimplify(turfLineString(points), { tolerance: toleranceMercator, mutate: true })
        .geometry.coordinates;
};

/**
 * Build the instance buffers of the animated arrow path layer, one instance per segment, the
 * straight line between 2 consecutive points of a path. Each path restarts its distance at 0.
 * Features that are not line strings, or have fewer than 2 distinct points, are skipped.
 *
 * @param features GeoJSON features, LineStrings with an optional `color` property (`#rrggbb` or `#rrggbbaa` string)
 * and an optional `arrows` property, `false` to draw a darker plain color instead of arrows
 * @param simplifyTolerance Details smaller than this distance, in pixels at zoom 0, are removed.
 * Distances along the paths stay those of the original geometry. Defaults to 0, no simplification.
 * @returns The instance data, with the origin at the center of the bounding box of all paths (see
 * `PathInstances.origin` for the precision)
 */
export const buildPathInstances = (features: Feature[], simplifyTolerance = 0): PathInstances => {
    const paths = features
        .filter(isLineStringFeature)
        .map((feature) => ({
            points: simplifyPoints(
                toDistinctMercatorPoints(feature.geometry.coordinates),
                simplifyTolerance / TILE_SIZE
            ),
            color: hexToRgbArray(feature.properties?.color, DEFAULT_COLOR_HEX),
            arrows: feature.properties?.arrows !== false,
        }))
        .filter((path) => path.points.length >= 2);
    const count = paths.reduce((total, path) => total + path.points.length - 1, 0);
    const segments = new Float32Array(count * SEGMENT_FLOATS);
    const colors = new Uint8Array(count * 4);
    if (count === 0) {
        return { origin: [0, 0], segments, colors, count };
    }

    const [minX, minY, maxX, maxY] = turfBbox(turfMultiPoint(paths.flatMap((path) => path.points)));
    const origin: [number, number] = [(minX + maxX) / 2, (minY + maxY) / 2];

    let segmentIndex = 0;
    for (const path of paths) {
        const lastIndex = path.points.length - 1;
        for (let i = 1; i <= lastIndex; i++) {
            const start = path.points[i - 1];
            const end = path.points[i];
            const previous = path.points[Math.max(i - 2, 0)];
            const next = path.points[Math.min(i + 1, lastIndex)];
            // Written in place, without temporary arrays: this runs for every segment of the data
            const offset = segmentIndex * SEGMENT_FLOATS;
            segments[offset] = previous[0] - origin[0];
            segments[offset + 1] = previous[1] - origin[1];
            segments[offset + 2] = start[0] - origin[0];
            segments[offset + 3] = start[1] - origin[1];
            segments[offset + 4] = end[0] - origin[0];
            segments[offset + 5] = end[1] - origin[1];
            segments[offset + 6] = next[0] - origin[0];
            segments[offset + 7] = next[1] - origin[1];
            segments[offset + 8] = start[2] * TILE_SIZE;
            segments[offset + 9] = end[2] * TILE_SIZE;
            segments[offset + 10] = path.arrows ? 1 : 0;
            colors.set(path.color, segmentIndex * 4);
            segmentIndex++;
        }
    }
    return { origin, segments, colors, count };
};
