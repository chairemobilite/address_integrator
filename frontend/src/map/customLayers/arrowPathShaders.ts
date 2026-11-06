/*
 * Copyright Polytechnique Montreal and contributors
 *
 * This file is licensed under the MIT License.
 * License text available at https://opensource.org/licenses/MIT
 */

// Shaders of `AnimatedArrowPathLayer`, with the vertex attribute locations and the quad corners they use

/** Vertex attribute locations, fixed in the shader with `layout(location = ...)` */
export const CORNER_LOCATION = 0;
export const PREVIOUS_LOCATION = 1;
export const START_LOCATION = 2;
export const END_LOCATION = 3;
export const NEXT_LOCATION = 4;
export const START_DISTANCE_LOCATION = 5;
export const END_DISTANCE_LOCATION = 6;
export const COLOR_LOCATION = 7;
export const ARROWS_LOCATION = 8;

/**
 * The 4 corners of the quad drawn for each segment (see the class description), as a triangle
 * strip: x is 0 at the segment start and 1 at its end, y is the side of the line (-1 or 1).
 * The vertex shader converts them to screen positions.
 */
export const QUAD_CORNERS = new Float32Array([0, -1, 1, -1, 0, 1, 1, 1]);

/*
 * Vertex shader, run on the GPU for the 4 corners of each segment quad, at every frame.
 * The quad is placed in screen space along the segment, extended past both ends by the half width
 * so the round caps and joins fit. The fragment shader cuts them round, and cuts each join on the
 * bisector of its two segments, so every pixel of a join is drawn by a single segment.
 */
export const vertexShader = `#version 300 es
uniform mat4 u_matrix;
uniform vec2 u_viewportPx;
uniform float u_halfWidthPx;
uniform float u_haloWidthPx;
uniform float u_distanceScale;
layout(location = ${CORNER_LOCATION}) in vec2 a_corner;
layout(location = ${PREVIOUS_LOCATION}) in vec2 a_previous;
layout(location = ${START_LOCATION}) in vec2 a_start;
layout(location = ${END_LOCATION}) in vec2 a_end;
layout(location = ${NEXT_LOCATION}) in vec2 a_next;
layout(location = ${START_DISTANCE_LOCATION}) in float a_startDistance;
layout(location = ${END_DISTANCE_LOCATION}) in float a_endDistance;
layout(location = ${COLOR_LOCATION}) in vec4 a_color;
layout(location = ${ARROWS_LOCATION}) in float a_arrows;
flat out float v_arrows;
// Position from the segment start: x along the segment, y across, in physical pixels
out vec2 v_segmentPx;
out float v_segmentLengthPx;
out float v_startDistancePx;
// Distance along the original path per pixel along the segment, which is shorter when simplified
flat out float v_distancePerPx;
out vec4 v_color;
// Normals of the join bisectors at the start and end, pointing forward along the path, in the
// (along, across) frame. Zero when there is no join to cut: path end or U-turn.
flat out vec2 v_startBisector;
flat out vec2 v_endBisector;

vec2 toScreenPx(vec4 clipPosition) {
    return clipPosition.xy / clipPosition.w * 0.5 * u_viewportPx;
}

// Bisector normal of the join between this segment, along x, and a neighbor segment of direction
// (from -> to) in screen pixels
vec2 joinBisector(vec2 fromPx, vec2 toPx, vec2 direction, vec2 normal) {
    vec2 delta = toPx - fromPx;
    float lengthPx = length(delta);
    if (lengthPx < 0.001) {
        return vec2(0.0);
    }
    vec2 neighborDirection = vec2(dot(delta, direction), dot(delta, normal)) / lengthPx;
    vec2 sum = vec2(1.0, 0.0) + neighborDirection;
    return length(sum) < 0.001 ? vec2(0.0) : normalize(sum);
}

void main() {
    vec2 startPx = toScreenPx(u_matrix * vec4(a_start, 0.0, 1.0));
    vec2 endPx = toScreenPx(u_matrix * vec4(a_end, 0.0, 1.0));
    vec2 delta = endPx - startPx;
    float lengthPx = length(delta);
    vec2 direction = lengthPx > 0.0 ? delta / lengthPx : vec2(1.0, 0.0);
    vec2 normal = vec2(-direction.y, direction.x);

    // One extra pixel leaves room for the antialiased edge
    float extentPx = u_halfWidthPx + u_haloWidthPx + 1.0;
    float along = a_corner.x * lengthPx + (a_corner.x * 2.0 - 1.0) * extentPx;
    float across = a_corner.y * extentPx;
    vec2 positionPx = startPx + direction * along + normal * across;
    gl_Position = vec4(positionPx / (0.5 * u_viewportPx), 0.0, 1.0);

    v_segmentPx = vec2(along, across);
    v_segmentLengthPx = lengthPx;
    v_startDistancePx = a_startDistance * u_distanceScale;
    v_distancePerPx = lengthPx > 0.0 ? (a_endDistance - a_startDistance) * u_distanceScale / lengthPx : 1.0;
    v_color = a_color;
    v_arrows = a_arrows;
    v_startBisector = joinBisector(toScreenPx(u_matrix * vec4(a_previous, 0.0, 1.0)), startPx, direction, normal);
    v_endBisector = joinBisector(endPx, toScreenPx(u_matrix * vec4(a_next, 0.0, 1.0)), direction, normal);
}
`;

/*
 * Fragment shader, run on the GPU for each pixel covered by a segment quad, at every frame. It
 * gives the pixel its color: line, white border, arrow pattern, halo, or nothing (discard).
 * The arrow pattern is computed in pattern units, the half width of the line at full width, so it
 * does not change when the line gets narrower. The arrows are fixed on the map while
 * zooming: their spacing on screen doubles within each zoom level, then new arrows appear between
 * them at the next level. When the level changes, the patterns of both levels are crossfaded.
 * Colors are output with premultiplied alpha, as expected by MapLibre's blending.
 */
export const fragmentShader = `#version 300 es
precision highp float;
uniform float u_halfWidthPx;
// Halo around the line, not premultiplied, fading out to transparent at its outer edge like a shadow.
// No halo when its width is 0.
uniform float u_haloWidthPx;
uniform vec4 u_haloColor;
uniform float u_patternUnitPx;
// Arrow patterns of the previous and current zoom levels: spacing, pattern length and offset,
// in pattern units. The pattern is at the end of each spacing.
uniform vec3 u_previousPattern;
uniform vec3 u_currentPattern;
// 0 shows the previous pattern, 1 the current one
uniform float u_patternBlend;
// Darkest mix of black in the arrows, from 0 (no black) to 1
uniform float u_arrowDarkness;
flat in float v_arrows;
in vec2 v_segmentPx;
in float v_segmentLengthPx;
in float v_startDistancePx;
flat in float v_distancePerPx;
in vec4 v_color;
flat in vec2 v_startBisector;
flat in vec2 v_endBisector;
out vec4 fragColor;

// Color of the arrow pattern at a distance along the path, in pattern units
vec3 arrowColor(float distanceSoFar, vec3 pattern) {
    float spacing = pattern.x;
    float arrowLength = pattern.y;
    float arrowIndex = mod(distanceSoFar - pattern.z, spacing);
    // The arrow keeps its length: the extra spacing is plain color before it
    float percentOfDistanceBetweenArrows = 1.0 - max(arrowIndex - (spacing - arrowLength), 0.0) / arrowLength;

    if (percentOfDistanceBetweenArrows < 0.5) {
        float percentBlack = percentOfDistanceBetweenArrows / 0.5 * u_arrowDarkness;
        return mix(v_color.rgb, vec3(0.0), percentBlack);
    } else if (percentOfDistanceBetweenArrows < 0.75) {
        float percentWhite = (1.0 - (percentOfDistanceBetweenArrows - 0.5) * 4.0) * 0.75;
        return mix(v_color.rgb, vec3(1.0), percentWhite);
    }
    return v_color.rgb;
}

void main() {
    float along = v_segmentPx.x;
    float across = v_segmentPx.y;
    // The other side of a bisector is drawn by the neighbor segment
    if (dot(v_segmentPx, v_startBisector) < 0.0 || dot(v_segmentPx - vec2(v_segmentLengthPx, 0.0), v_endBisector) > 0.0) {
        discard;
    }
    // Distance to the line axis: across the body, to the nearest end in the round caps and joins
    float axisDistancePx = along < 0.0
        ? length(v_segmentPx)
        : along > v_segmentLengthPx ? length(vec2(along - v_segmentLengthPx, across)) : abs(across);
    // Antialiased edges, 1 physical pixel wide
    float outerRadiusPx = u_halfWidthPx + u_haloWidthPx;
    float coverage = 1.0 - smoothstep(outerRadiusPx - 0.5, outerRadiusPx + 0.5, axisDistancePx);
    if (coverage <= 0.0) {
        discard;
    }
    float lineCoverage = 1.0 - smoothstep(u_halfWidthPx - 0.5, u_halfWidthPx + 0.5, axisDistancePx);

    // Radial in the round caps and joins, so the white border follows them
    float percentFromCenter = min(axisDistancePx / u_halfWidthPx, 1.0);
    // percentFromCenter * 2.0 makes the arrow twice as pointy, scaled to keep its angle on narrow lines.
    float distanceSoFar = (v_startDistancePx + along * v_distancePerPx) / u_patternUnitPx
        + percentFromCenter * 2.0 * u_halfWidthPx / u_patternUnitPx;
    // Without arrows, the whole path has the darkest color of the arrows
    vec3 finalColor = v_arrows < 0.5
        ? mix(v_color.rgb, vec3(0.0), u_arrowDarkness)
        : u_patternBlend < 1.0
        ? mix(arrowColor(distanceSoFar, u_previousPattern), arrowColor(distanceSoFar, u_currentPattern), u_patternBlend)
        : arrowColor(distanceSoFar, u_currentPattern);

    // Create white border effect on the edges
    float borderWidth = 0.4; // Adjust this value to control border thickness
    float borderFactor = smoothstep(1.0 - borderWidth, 1.0, percentFromCenter);

    // Apply white border with antialiasing
    finalColor = mix(finalColor, vec3(1.0), borderFactor);
    float haloAlpha = u_haloWidthPx > 0.0
        ? u_haloColor.a * (1.0 - smoothstep(u_halfWidthPx, outerRadiusPx, axisDistancePx))
        : 0.0;
    vec4 halo = vec4(u_haloColor.rgb * haloAlpha, haloAlpha);
    // The color alpha makes the whole path transparent, halo included
    fragColor = mix(halo, vec4(finalColor, 1.0), lineCoverage) * coverage * v_color.a;
}
`;
