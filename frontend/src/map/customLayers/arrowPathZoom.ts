/*
 * Copyright Polytechnique Montreal and contributors
 *
 * This file is licensed under the MIT License.
 * License text available at https://opensource.org/licenses/MIT
 */

// Zoom-dependent sizes and speed of the paths of `AnimatedArrowPathLayer`

/** Width ratio at this zoom and below, to keep the paths readable when zoomed out */
const NARROW_WIDTH_RATIO = 0.5;
const NARROW_WIDTH_ZOOM = 10;
/** Zoom from which the line has its full width, increasing linearly from `NARROW_WIDTH_ZOOM` */
const FULL_WIDTH_ZOOM = 12;

/**
 * Line width ratio for a zoom, from `NARROW_WIDTH_RATIO` to 1.
 *
 * @param zoom The map zoom
 * @returns The ratio to apply to the full line width
 */
export const widthRatioForZoom = (zoom: number): number => {
    const progress = Math.min(
        Math.max((zoom - NARROW_WIDTH_ZOOM) / (FULL_WIDTH_ZOOM - NARROW_WIDTH_ZOOM), 0),
        1
    );
    return NARROW_WIDTH_RATIO + (1 - NARROW_WIDTH_RATIO) * progress;
};

/** Zoom below which the arrows get denser on screen, since the paths get short */
const DENSE_ARROWS_ZOOM = 12;
/** Arrows on screen are this many times denser when zoomed out, from about zoom 10.4 */
const MAX_ARROW_DENSITY = 3;

/**
 * Zoom level giving the arrow spacing on the map, `zoom0Spacing / 2^level`. Below
 * `DENSE_ARROWS_ZOOM`, the level stays the same until the arrows are `MAX_ARROW_DENSITY` times
 * closer on screen, then decreases by 1 at each zoom again.
 *
 * @param zoom The map zoom
 * @returns The integer zoom level of the arrow spacing
 */
export const arrowZoomLevel = (zoom: number): number => {
    const densityZoomShift = Math.min(
        Math.max(DENSE_ARROWS_ZOOM - zoom, 0),
        Math.log2(MAX_ARROW_DENSITY)
    );
    return Math.floor(zoom + densityZoomShift);
};

/**
 * Arrow speed along the path, in CSS pixels per second. It increases with the zoom, since the
 * same speed looks too fast when zoomed out: about 41 px/s at zoom 12, 69 px/s at zoom 16 and
 * 199 px/s at zoom 20. The formula has a pole at zoom 22.1, so the zoom is capped at 20.
 *
 * @param zoom The map zoom
 * @returns The speed in CSS pixels per second
 */
export const arrowSpeedCssPixelsPerSecond = (zoom: number): number =>
    (0.004 * Math.pow(2, 15.6) * 19) / (199 - 9 * Math.min(zoom, 20));
