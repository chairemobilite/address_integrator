/*
 * Copyright Polytechnique Montreal and contributors
 *
 * This file is licensed under the MIT License.
 * License text available at https://opensource.org/licenses/MIT
 */
import type { CustomRenderMethodInput, Map as MapLibreMap } from 'maplibre-gl';
import type { Feature } from 'geojson';
import { mat4 } from 'gl-matrix';
import type { AnimatedCustomLayer } from './AnimatedCustomLayer.js';
import { createBuffer, createProgram, getUniformLocation } from './glUtils.js';
import { buildPathInstances, type PathInstances, SEGMENT_FLOATS } from './pathGeometry.js';
import {
    ARROWS_LOCATION,
    COLOR_LOCATION,
    CORNER_LOCATION,
    END_DISTANCE_LOCATION,
    END_LOCATION,
    fragmentShader,
    NEXT_LOCATION,
    PREVIOUS_LOCATION,
    QUAD_CORNERS,
    START_DISTANCE_LOCATION,
    START_LOCATION,
    vertexShader,
} from './arrowPathShaders.js';
import {
    arrowSpeedCssPixelsPerSecond,
    arrowZoomLevel,
    widthRatioForZoom,
} from './arrowPathZoom.js';

/** Longest frame interval used to advance the arrows, so they do not jump after a pause (e.g. hidden tab) */
const MAX_FRAME_SECONDS = 0.1;
/**
 * Shortest arrow spacing, as a ratio of `arrowSpacing`. From zoom 12, the spacing on screen
 * doubles within each zoom level, from 90 to 180 CSS pixels with the default values.
 */
const MIN_SPACING_RATIO = 0.5;
/** Length of the arrow, without the plain color before it, as a ratio of the pattern length */
const ARROW_RATIO = 0.75;

/**
 * Path details smaller than this, in CSS pixels at the integer zoom below the current one, are
 * removed, so short segments do not show their shape when zoomed out.
 */
const SIMPLIFY_TOLERANCE_PX = 1.5;

/** Duration of the crossfade between the arrows of 2 zoom levels, when arrows are added or removed */
const LEVEL_FADE_MS = 300;

/** Halo drawn around the line, on each side, fading out to transparent like a soft shadow */
export type PathHalo = {
    /** [r, g, b, a], each from 0 to 1 */
    color: [number, number, number, number];
    /** Halo width on each side of the line, in CSS pixels */
    widthPx: number;
};

/**
 * GL resources, created on the first `render` and released in `onRemove`. MapLibre caches the GL
 * state (bound buffers, vertex array) and only resets that cache after `render`, so all GL calls
 * that change bindings happen in `render`.
 */
type GlResources = {
    gl: WebGL2RenderingContext;
    program: WebGLProgram;
    vao: WebGLVertexArrayObject;
    buffers: WebGLBuffer[];
    segmentBuffer: WebGLBuffer;
    colorBuffer: WebGLBuffer;
    uniforms: {
        matrix: WebGLUniformLocation;
        viewportPx: WebGLUniformLocation;
        halfWidthPx: WebGLUniformLocation;
        haloWidthPx: WebGLUniformLocation;
        haloColor: WebGLUniformLocation;
        patternUnitPx: WebGLUniformLocation;
        distanceScale: WebGLUniformLocation;
        previousPattern: WebGLUniformLocation;
        currentPattern: WebGLUniformLocation;
        patternBlend: WebGLUniformLocation;
        arrowDarkness: WebGLUniformLocation;
    };
};

/**
 * MapLibre custom layer drawing paths with round caps and joins, and arrows moving along them.
 * The line width is in CSS pixels, narrower when zoomed out. The layer does not handle mouse events: the
 * MapLibre line layer of the same data receives them.
 *
 * Terms used in this file:
 * - Segment: the straight line between 2 consecutive points of a LineString. A path of n points
 *   has n - 1 segments. This is the geometric term, not a transit path segment between 2 nodes.
 * - Quad: the rectangle, made of 2 triangles, that the GPU draws for one segment. It covers the
 *   segment and its round ends, and the fragment shader decides the color of each of its pixels.
 * - Instance: one segment in the instanced draw call. The GPU draws the same 4 quad corners once per
 *   segment, each time with the attributes of that segment (its points, distances and color), so
 *   all the paths are drawn by a single draw call.
 *
 * When each part runs:
 * - `setData`, on the CPU, when the data changes: keeps the features for the next frame.
 * - `render`, called by MapLibre at every frame drawn. Frames are drawn continuously while the
 *   arrows move, and only when the map changes otherwise.
 * - `updateInstances`, on the CPU, in `render` when the data or the integer zoom changes: builds the
 *   segments, simplified for the zoom (see `buildPathInstances`).
 * - `uploadInstances`, in `render` after `updateInstances`: copies the segments to the GPU.
 * - `createResources`, at the first `render` after the layer is added to the map.
 * - `advanceArrows`, `updateArrowLevel` and `arrowPattern`, on the CPU, at every frame: a few
 *   operations to compute the shader parameters (uniforms).
 * - The shaders, on the GPU, at every frame.
 */
export default class AnimatedArrowPathLayer implements AnimatedCustomLayer {
    readonly id: string;
    readonly type = 'custom' as const;
    readonly renderingMode = '2d' as const;

    private readonly widthCssPixels: number;
    private readonly arrowSpacing: number;
    private readonly halo: PathHalo | undefined;
    private readonly arrowDarkness: number;
    private map: MapLibreMap | undefined;
    private resources: GlResources | undefined;
    private features: Feature[] = [];
    private instances: PathInstances = buildPathInstances([]);
    /** Integer zoom of the simplification of `instances`, undefined when they must be rebuilt */
    private instancesZoomLevel: number | undefined;
    /** Whether `instances` changed since the last upload to the GPU */
    private instancesDirty = true;
    private animationEnabled: boolean;
    /** Arrow position along the paths, in pixels at zoom 0, in [0, arrow spacing at zoom 0) */
    private arrowOffset = 0;
    /** `performance.now()` of the previous animated frame */
    private previousFrameTime: number | undefined;
    /** Zoom level of the arrow spacing, from `arrowZoomLevel`, and the one before it changed */
    private arrowLevel: number | undefined;
    private previousArrowLevel = 0;
    /** `performance.now()` of the last arrow level change, to crossfade both levels */
    private arrowLevelChangeTime = 0;

    /**
     * @param options.id Unique layer id in the map style
     * @param options.widthPx Line width in CSS pixels from zoom 12, narrower below. Defaults to 12.
     * @param options.arrowSpacing Longest arrow spacing on screen, in half widths of the full width line. It is
     * also the length of the arrow pattern, the arrow being 3/4 of it. Defaults to 30.
     * @param options.halo Halo drawn around the line. Defaults to no halo.
     * @param options.arrowDarkness Darkest mix of black in the arrows, from 0 (no black) to 1. Defaults to 0.5.
     * @param options.disableAnimation Set to `true` to draw static arrows, without continuous repaint
     */
    constructor(options: {
        id: string;
        widthPx?: number;
        arrowSpacing?: number;
        halo?: PathHalo;
        arrowDarkness?: number;
        disableAnimation?: boolean;
    }) {
        this.id = options.id;
        this.widthCssPixels = options.widthPx ?? 12;
        this.arrowSpacing = options.arrowSpacing ?? 30;
        this.halo = options.halo;
        this.arrowDarkness = options.arrowDarkness ?? 0.5;
        this.animationEnabled = !options.disableAnimation;
    }

    /**
     * Replace the paths to draw.
     * @param features GeoJSON LineString features, with an optional `color` property
     */
    setData(features: Feature[]): void {
        this.features = features;
        this.instancesZoomLevel = undefined;
        this.map?.triggerRepaint();
    }

    /**
     * Start or stop the arrows. When stopped, the arrows stay where they are.
     * @param enabled Whether the arrows move
     */
    setAnimationEnabled(enabled: boolean): void {
        this.animationEnabled = enabled;
        this.previousFrameTime = undefined;
        this.map?.triggerRepaint();
    }

    /** Called by MapLibre when the layer is added to the map */
    onAdd(map: MapLibreMap): void {
        // A style replacement can drop the layer without calling onRemove, then add it again
        this.releaseResources();
        this.map = map;
    }

    /** Called by MapLibre when the layer is removed from the map */
    onRemove(): void {
        this.releaseResources();
        this.map = undefined;
    }

    /**
     * Draw the paths. Called by MapLibre at every frame drawn, see the class description.
     * @param gl The map WebGL context
     * @param options Projection of the current frame, from MapLibre
     */
    render(gl: WebGL2RenderingContext, options: CustomRenderMethodInput): void {
        const map = this.map;
        if (!map) {
            return;
        }
        const zoom = map.getZoom();
        this.updateInstances(Math.floor(zoom));
        if (this.instances.count === 0) {
            return;
        }
        this.resources ??= this.createResources(gl);
        const resources = this.resources;
        if (this.instancesDirty) {
            this.uploadInstances(resources);
        }
        const pixelRatio = map.getPixelRatio();
        this.advanceArrows(zoom);

        // Translate the Mercator matrix to the local origin in float64, then convert to float32:
        // the vertex positions stay small and keep their precision at high zoom.
        const [originX, originY] = this.instances.origin;
        const matrix = mat4.translate(
            new Float64Array(16),
            options.defaultProjectionData.mainMatrix,
            [originX, originY, 0]
        );

        // Shader parameters (uniforms), the same for all segments of this frame
        gl.useProgram(resources.program);
        gl.uniformMatrix4fv(resources.uniforms.matrix, false, Float32Array.from(matrix));
        gl.uniform2f(resources.uniforms.viewportPx, gl.drawingBufferWidth, gl.drawingBufferHeight);
        gl.uniform1f(
            resources.uniforms.halfWidthPx,
            (this.widthCssPixels / 2) * widthRatioForZoom(zoom) * pixelRatio
        );
        gl.uniform1f(resources.uniforms.patternUnitPx, (this.widthCssPixels / 2) * pixelRatio);
        gl.uniform1f(resources.uniforms.haloWidthPx, (this.halo?.widthPx ?? 0) * pixelRatio);
        gl.uniform4fv(resources.uniforms.haloColor, this.halo?.color ?? [0, 0, 0, 0]);
        // Distances are in pixels at zoom 0: scale them to physical pixels at the current zoom
        gl.uniform1f(resources.uniforms.distanceScale, Math.pow(2, zoom) * pixelRatio);
        const arrowLevel = arrowZoomLevel(zoom);
        const patternBlend = this.updateArrowLevel(arrowLevel);
        gl.uniform3fv(
            resources.uniforms.previousPattern,
            this.arrowPattern(this.previousArrowLevel, zoom)
        );
        gl.uniform3fv(resources.uniforms.currentPattern, this.arrowPattern(arrowLevel, zoom));
        gl.uniform1f(resources.uniforms.patternBlend, patternBlend);
        gl.uniform1f(resources.uniforms.arrowDarkness, this.arrowDarkness);

        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.disable(gl.DEPTH_TEST);
        gl.disable(gl.STENCIL_TEST);
        gl.disable(gl.CULL_FACE);

        // Draw the 4 quad corners once per segment
        gl.bindVertexArray(resources.vao);
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.instances.count);
        gl.bindVertexArray(null);

        // Ask MapLibre for the next frame while something moves
        if (this.animationEnabled || patternBlend < 1) {
            map.triggerRepaint();
        }
    }

    /**
     * Rebuild the segments, simplified for the zoom level, when the data or the level changes.
     * Called at every frame, on the CPU, and does nothing otherwise.
     * @param zoomLevel Integer zoom
     */
    private updateInstances(zoomLevel: number): void {
        if (zoomLevel === this.instancesZoomLevel) {
            return;
        }
        this.instances = buildPathInstances(
            this.features,
            SIMPLIFY_TOLERANCE_PX / Math.pow(2, zoomLevel)
        );
        this.instancesZoomLevel = zoomLevel;
        this.instancesDirty = true;
    }

    /**
     * Follow the arrow zoom level, and start a crossfade from the previous level when it changes.
     * Called at every frame, on the CPU.
     * @param level The current zoom level of the arrow spacing, from `arrowZoomLevel`
     * @returns The crossfade progress, from 0 (previous level) to 1 (current level)
     */
    private updateArrowLevel(level: number): number {
        const now = performance.now();
        if (this.arrowLevel === undefined) {
            this.arrowLevel = level;
            this.previousArrowLevel = level;
        } else if (level !== this.arrowLevel) {
            this.previousArrowLevel = this.arrowLevel;
            this.arrowLevel = level;
            this.arrowLevelChangeTime = now;
        }
        return Math.min((now - this.arrowLevelChangeTime) / LEVEL_FADE_MS, 1);
    }

    /**
     * Arrow pattern of a zoom level, for the shader. Arrows are spaced on the map by a power of 2
     * of the zoom 0 spacing, so the arrows of a zoom level stay in place at the next one, where new
     * arrows are added between them. Called twice per frame, on the CPU: previous and current level.
     * @param level Zoom level of the arrow spacing
     * @param zoom The map zoom
     * @returns Spacing, pattern length and offset on screen, in pattern units
     */
    private arrowPattern(level: number, zoom: number): [number, number, number] {
        const spacingOnMap = this.zoom0Spacing() / Math.pow(2, level);
        const offset =
            ((this.arrowOffset % spacingOnMap) * Math.pow(2, zoom)) / (this.widthCssPixels / 2);
        const spacing = MIN_SPACING_RATIO * this.arrowSpacing * Math.pow(2, zoom - level);
        // Shorter pattern when the arrows are close, so they touch without overlapping
        return [spacing, Math.min(this.arrowSpacing, spacing / ARROW_RATIO), offset];
    }

    /** Spacing between arrows on the map, in pixels at zoom 0 */
    private zoom0Spacing(): number {
        return (MIN_SPACING_RATIO * this.arrowSpacing * this.widthCssPixels) / 2;
    }

    /**
     * Move the arrows by the time elapsed since the previous frame. Called at every frame, on the
     * CPU. The offset is accumulated in float64, in map units, so the arrows stay in place when the
     * zoom changes. It is wrapped on the zoom 0 spacing, a multiple of the spacing at any higher
     * zoom level. The shader then draws the arrows at this offset.
     * @param zoom The map zoom
     */
    private advanceArrows(zoom: number): void {
        if (!this.animationEnabled) {
            return;
        }
        const now = performance.now();
        const elapsedSeconds =
            this.previousFrameTime === undefined
                ? 0
                : Math.min((now - this.previousFrameTime) / 1000, MAX_FRAME_SECONDS);
        this.previousFrameTime = now;
        const zoom0PixelsPerSecond = arrowSpeedCssPixelsPerSecond(zoom) / Math.pow(2, zoom);
        this.arrowOffset =
            (this.arrowOffset + elapsedSeconds * zoom0PixelsPerSecond) % this.zoom0Spacing();
    }

    /**
     * Create the GPU resources, at the first `render` after the layer is added to the map:
     * - the program: the vertex and fragment shaders, compiled and linked;
     * - 3 buffers, GPU memory holding the vertex attributes: the quad corners, written here once
     *   and shared by all segments, and the segments and their colors, written by `uploadInstances`;
     * - the vertex array (VAO), which records how the shader attributes read the buffers: the
     *   corners advance per vertex, the segments and colors per instance (`vertexAttribDivisor`);
     * - the locations of the shader parameters (uniforms), set at every frame by `render`.
     * @param gl The map WebGL context
     * @returns The created resources
     */
    private createResources(gl: WebGL2RenderingContext): GlResources {
        const program = createProgram(gl, vertexShader, fragmentShader);
        const vao = gl.createVertexArray();
        if (!vao) {
            gl.deleteProgram(program);
            throw new Error('Could not create WebGL vertex array');
        }
        const cornerBuffer = createBuffer(gl);
        const segmentBuffer = createBuffer(gl);
        const colorBuffer = createBuffer(gl);
        const segmentStride = SEGMENT_FLOATS * Float32Array.BYTES_PER_ELEMENT;

        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, cornerBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, QUAD_CORNERS, gl.STATIC_DRAW);
        gl.enableVertexAttribArray(CORNER_LOCATION);
        gl.vertexAttribPointer(CORNER_LOCATION, 2, gl.FLOAT, false, 0, 0);

        // Each segment is SEGMENT_FLOATS floats, read by these attributes (see `buildPathInstances`)
        gl.bindBuffer(gl.ARRAY_BUFFER, segmentBuffer);
        const segmentAttributes: [location: number, size: number, offsetFloats: number][] = [
            [PREVIOUS_LOCATION, 2, 0],
            [START_LOCATION, 2, 2],
            [END_LOCATION, 2, 4],
            [NEXT_LOCATION, 2, 6],
            [START_DISTANCE_LOCATION, 1, 8],
            [END_DISTANCE_LOCATION, 1, 9],
            [ARROWS_LOCATION, 1, 10],
        ];
        for (const [location, size, offsetFloats] of segmentAttributes) {
            gl.enableVertexAttribArray(location);
            gl.vertexAttribPointer(
                location,
                size,
                gl.FLOAT,
                false,
                segmentStride,
                offsetFloats * Float32Array.BYTES_PER_ELEMENT
            );
            gl.vertexAttribDivisor(location, 1);
        }

        gl.bindBuffer(gl.ARRAY_BUFFER, colorBuffer);
        gl.enableVertexAttribArray(COLOR_LOCATION);
        gl.vertexAttribPointer(COLOR_LOCATION, 4, gl.UNSIGNED_BYTE, true, 0, 0);
        gl.vertexAttribDivisor(COLOR_LOCATION, 1);
        gl.bindVertexArray(null);
        gl.bindBuffer(gl.ARRAY_BUFFER, null);

        return {
            gl,
            program,
            vao,
            buffers: [cornerBuffer, segmentBuffer, colorBuffer],
            segmentBuffer,
            colorBuffer,
            uniforms: {
                matrix: getUniformLocation(gl, program, 'u_matrix'),
                viewportPx: getUniformLocation(gl, program, 'u_viewportPx'),
                halfWidthPx: getUniformLocation(gl, program, 'u_halfWidthPx'),
                haloWidthPx: getUniformLocation(gl, program, 'u_haloWidthPx'),
                haloColor: getUniformLocation(gl, program, 'u_haloColor'),
                patternUnitPx: getUniformLocation(gl, program, 'u_patternUnitPx'),
                distanceScale: getUniformLocation(gl, program, 'u_distanceScale'),
                previousPattern: getUniformLocation(gl, program, 'u_previousPattern'),
                currentPattern: getUniformLocation(gl, program, 'u_currentPattern'),
                patternBlend: getUniformLocation(gl, program, 'u_patternBlend'),
                arrowDarkness: getUniformLocation(gl, program, 'u_arrowDarkness'),
            },
        };
    }

    /**
     * Copy the segments and their colors from the CPU to the GPU buffers. Called by `render` after
     * the segments are rebuilt, or the resources recreated.
     * @param resources The GPU resources
     */
    private uploadInstances(resources: GlResources): void {
        const { gl, segmentBuffer, colorBuffer } = resources;
        gl.bindBuffer(gl.ARRAY_BUFFER, segmentBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, this.instances.segments, gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, colorBuffer);
        gl.bufferData(gl.ARRAY_BUFFER, this.instances.colors, gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, null);
        this.instancesDirty = false;
    }

    /** Free the GPU resources, when the layer is added or removed. They are recreated at the next `render`. */
    private releaseResources(): void {
        const resources = this.resources;
        if (!resources) {
            return;
        }
        const { gl } = resources;
        resources.buffers.forEach((buffer) => gl.deleteBuffer(buffer));
        gl.deleteVertexArray(resources.vao);
        gl.deleteProgram(resources.program);
        this.resources = undefined;
        this.instancesDirty = true;
    }
}
