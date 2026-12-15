import type { Feature, GeoJsonProperties, LineString } from 'geojson';

const SIDES = ['gauche', 'droite'];

/**
 * Highlight colors of the RQRR segments related to the selected one, translucent so the selected one stands out.
 * The selected one is a slightly darker blue than the RQRR segments line.
 */
export const RQRR_HIGHLIGHT_COLORS = {
    selected: '#4ba3ef',
    /** Same name in the same municipality, discriminator included */
    sameName: '#cfe8ff99',
    /** Same name in the same municipality, but another discriminator or none */
    otherDiscriminator: '#e5393599',
};

/** Highlight color of the features related to the selected one which differ from the other source: the ones to
 * correct among those of its street, opaque to stand out */
export const DIFFERING_HIGHLIGHT_COLOR = '#e53935';

/**
 * Highlight of a segment compared to the selected one, from the sides of both in the same municipality
 * @param properties Properties of the segment, see `get_road_segments_geojson`
 * @param selected Properties of the selected segment
 * @returns The highlight, undefined when the segment is not related to the selected one
 */
const highlight = (
    properties: GeoJsonProperties,
    selected: GeoJsonProperties
): keyof typeof RQRR_HIGHLIGHT_COLORS | undefined => {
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
 * `sens_circulation` of the one-way segments, in the digitization direction and against it. 0 is two-way, and the
 * rare codes 3 to 8 are not documented: they are shown as two-way.
 */
const ONE_WAY = ['1', AGAINST_DIGITIZATION];

/**
 * LineString feature drawn in the other direction, other features unchanged
 * @param feature Line feature
 */
export const reversed = (feature: Feature): Feature => {
    if (feature.geometry.type !== 'LineString') {
        return feature;
    }
    const coordinates = [...(feature.geometry as LineString).coordinates].reverse();
    return { ...feature, geometry: { type: 'LineString', coordinates } };
};

/**
 * RQRR segment in its traffic direction, for the arrows
 * @param segment RQRR road segment, see `get_road_segments_geojson`
 */
const inTrafficDirection = (segment: Feature): Feature =>
    segment.properties?.sens_circulation === AGAINST_DIGITIZATION ? reversed(segment) : segment;

/**
 * Selected feature and the features related to it, with their highlight color in the `color` property, and
 * `arrows` false for the two-way features, drawn in a darker plain color instead (see `AnimatedArrowPaths`)
 * @param features Line features of the map layer
 * @param selectedId Id of the selected feature
 * @param groupIds Ids of the features grouped with the selected one, highlighted like it
 * @param differingIds Ids of the features differing from the other source: those related to the selected one
 * have `DIFFERING_HIGHLIGHT_COLOR`, and are then the only related features highlighted, so that the features to
 * correct are not searched among the others
 * @param relatedColor Highlight color of a feature compared to the selected one, undefined when not related
 * @param selectedColor Highlight color of the selected feature
 * @param isOneWay Whether the feature is one-way, so drawn with arrows
 * @param direction Feature drawn in the direction of its arrows, the feature itself by default
 * @returns The highlighted features, the selected one and its group last so they are drawn on top
 */
export const highlightRelated = (
    features: Feature[],
    selectedId: number | undefined,
    groupIds: number[],
    differingIds: number[],
    relatedColor: (feature: Feature, selected: Feature) => string | undefined,
    selectedColor: string,
    isOneWay: (feature: Feature) => boolean,
    direction: (feature: Feature) => Feature = (feature) => feature
): Feature[] => {
    const selected = features.find((feature) => feature.id === selectedId);
    if (!selected) {
        return [];
    }
    const differing = new Set(differingIds);
    const toHighlight = (feature: Feature, color: string): Feature => ({
        ...direction(feature),
        properties: { color, arrows: isOneWay(feature) },
    });
    const isSelected = (feature: Feature) =>
        feature === selected || (typeof feature.id === 'number' && groupIds.includes(feature.id));
    const related = features.flatMap((feature) => {
        const color = isSelected(feature) ? undefined : relatedColor(feature, selected);
        if (!color) {
            return [];
        }
        const isDiffering = typeof feature.id === 'number' && differing.has(feature.id);
        return [{ feature, color, isDiffering }];
    });
    const differingRelated = related.filter(({ isDiffering }) => isDiffering);
    return [
        ...(differingRelated.length > 0
            ? differingRelated.map(({ feature }) => toHighlight(feature, DIFFERING_HIGHLIGHT_COLOR))
            : related.map(({ feature, color }) => toHighlight(feature, color))),
        ...features.filter(isSelected).map((feature) => toHighlight(feature, selectedColor)),
    ];
};

/**
 * Selected RQRR segment and the segments related to it (see `highlight`), with their highlight color in the
 * `color` property, and the one-way segments against the digitization direction reversed so the arrows follow the
 * traffic
 * @param segments RQRR road segments, see `get_road_segments_geojson`
 * @param selectedId Id of the selected segment
 * @param groupIds Ids of the segments grouped with the selected one, highlighted like it
 * @param differingIds Ids of the segments differing from OSM, see `highlightRelated`
 * @returns The highlighted segments, the selected one and its group last so they are drawn on top
 */
export const highlightedSegments = (
    segments: Feature[],
    selectedId?: number,
    groupIds: number[] = [],
    differingIds: number[] = []
): Feature[] =>
    highlightRelated(
        segments,
        selectedId,
        groupIds,
        differingIds,
        (segment, selected) => {
            const found = highlight(segment.properties, selected.properties);
            return found && RQRR_HIGHLIGHT_COLORS[found];
        },
        RQRR_HIGHLIGHT_COLORS.selected,
        (segment) => ONE_WAY.includes(segment.properties?.sens_circulation),
        inTrafficDirection
    );

/**
 * Ids of the segments having one of the street names on a side, with its discriminator or without: the OSM
 * `name` of a street has no discriminator
 * @param segments RQRR segments, see `get_road_segments_geojson`
 * @param names Street names, e.g. those of the selected OSM street
 * @returns The ids of the segments of these streets
 */
export const segmentIdsNamed = (segments: Feature[], names: string[]): number[] =>
    names.length === 0
        ? []
        : segments
              .filter((segment) =>
                  SIDES.some((side) =>
                      [`odonyme_${side}`, `odonyme_sans_discriminant_${side}`].some((property) =>
                          names.includes(segment.properties?.[property])
                      )
                  )
              )
              .map((segment) => segment.id as number);
