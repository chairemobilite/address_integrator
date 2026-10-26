import type { Feature, GeoJsonProperties, LineString } from 'geojson';

const SIDES = ['gauche', 'droite'];

/** Highlight colors of the segments related to the selected one, translucent so the selected one stands out */
export const HIGHLIGHT_COLORS = {
    selected: '#ffd400',
    /** Same name in the same municipality, discriminator included */
    sameName: '#fff0a099',
    /** Same name in the same municipality, but another discriminator or none */
    otherDiscriminator: '#e5393599',
};

/**
 * Highlight of a segment compared to the selected one, from the sides of both in the same municipality
 * @param properties Properties of the segment, see `get_road_segments_geojson`
 * @param selected Properties of the selected segment
 * @returns The highlight, undefined when the segment is not related to the selected one
 */
const highlight = (
    properties: GeoJsonProperties,
    selected: GeoJsonProperties
): keyof typeof HIGHLIGHT_COLORS | undefined => {
    const pairs = SIDES.flatMap((selectedSide) =>
        SIDES.map((side) => ({
            name: properties?.[`odonyme_${side}`],
            baseName: properties?.[`odonyme_sans_discriminant_${side}`],
            discriminator: properties?.[`discriminant_${side}`] ?? null,
            code: properties?.[`municipality_code_${side}`],
            selectedName: selected?.[`odonyme_${selectedSide}`],
            selectedBaseName: selected?.[`odonyme_sans_discriminant_${selectedSide}`],
            selectedDiscriminator: selected?.[`discriminant_${selectedSide}`] ?? null,
            selectedCode: selected?.[`municipality_code_${selectedSide}`],
        }))
    ).filter(
        ({ name, code, selectedCode }) => name != null && code != null && code === selectedCode
    );
    if (pairs.some(({ name, selectedName }) => name === selectedName)) {
        return 'sameName';
    }
    const otherDiscriminator = ({
        baseName,
        discriminator,
        selectedBaseName,
        selectedDiscriminator,
    }: (typeof pairs)[number]) =>
        selectedDiscriminator !== null &&
        baseName === selectedBaseName &&
        discriminator !== selectedDiscriminator;
    return pairs.some(otherDiscriminator) ? 'otherDiscriminator' : undefined;
};

/**
 * `sens_circulation` of the one-way segments whose traffic goes against the digitization direction. Inferred
 * from the data, not from the RQRR documentation: the parallel carriageway with the code 1 is on the right of the
 * digitization direction of 93% of the code 2 divided road segments, as expected with right-hand traffic.
 */
const AGAINST_DIGITIZATION = '2';

/**
 * Segment drawn with a highlight color, in its traffic direction for the arrows
 * @param segment RQRR road segment, see `get_road_segments_geojson`
 * @param color Highlight color
 */
const toHighlight = (segment: Feature, color: string): Feature => {
    const highlighted = { ...segment, properties: { color } };
    if (
        segment.properties?.sens_circulation !== AGAINST_DIGITIZATION ||
        segment.geometry.type !== 'LineString'
    ) {
        return highlighted;
    }
    const coordinates = [...(segment.geometry as LineString).coordinates].reverse();
    return { ...highlighted, geometry: { type: 'LineString', coordinates } };
};

/**
 * Selected segment and the segments related to it, with their highlight color in the `color` property, and the
 * one-way segments against the digitization direction reversed so the arrows follow the traffic
 * @param segments RQRR road segments, see `get_road_segments_geojson`
 * @param selectedId Id of the selected segment
 * @returns The highlighted segments, the selected one last so it is drawn on top
 */
export const highlightedSegments = (segments: Feature[], selectedId?: number): Feature[] => {
    const selected = segments.find((segment) => segment.id === selectedId);
    if (!selected) {
        return [];
    }
    const related = segments.flatMap((segment) => {
        const found =
            segment === selected ? undefined : highlight(segment.properties, selected.properties);
        return found ? [toHighlight(segment, HIGHLIGHT_COLORS[found])] : [];
    });
    return [...related, toHighlight(selected, HIGHLIGHT_COLORS.selected)];
};
