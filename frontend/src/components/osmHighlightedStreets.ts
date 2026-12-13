import type { Feature, GeoJsonProperties } from 'geojson';

import { highlightRelated, reversed } from './highlightedSegments.js';

/**
 * Highlight colors of the selected OSM street and of the streets with the same name, translucent so the selected
 * one stands out. The selected one is a slightly darker orange than the OSM streets line.
 */
export const OSM_HIGHLIGHT_COLORS = {
    selected: '#f57c00',
    sameName: '#ffe0b299',
};

/** Name tags of an OSM street, see `get_osm_streets_geojson` */
export const names = (properties: GeoJsonProperties): string[] =>
    ['name', 'name_left', 'name_right'].flatMap((tag) => properties?.[tag] ?? []);

/** OSM street in its traffic direction, for the arrows: reversed when `oneway=-1` */
const reverseAgainstWay = (street: Feature): Feature =>
    street.properties?.oneway === -1 ? reversed(street) : street;

/**
 * Selected OSM street and the streets of its municipality sharing one of its names (`name`, `name:left` or
 * `name:right`), with their highlight color in the `color` property. Only the one-way streets have arrows, in
 * their traffic direction (see `get_osm_streets_geojson`); the others have a darker plain color.
 * @param streets OSM streets, see `get_osm_streets_geojson`
 * @param selectedId Id of the selected street
 * @param groupIds Ids of the streets grouped with the selected one, highlighted like it
 * @param differingIds Ids of the streets differing from the RQRR, see `highlightRelated`
 * @returns The highlighted streets, the selected one and its group last so they are drawn on top
 */
export const osmHighlightedStreets = (
    streets: Feature[],
    selectedId?: number,
    groupIds: number[] = [],
    differingIds: number[] = []
): Feature[] =>
    highlightRelated(
        streets,
        selectedId,
        groupIds,
        differingIds,
        (street, selected) => {
            const selectedNames = names(selected.properties);
            const sameName =
                street.properties?.municipality_code === selected.properties?.municipality_code &&
                names(street.properties).some((name) => selectedNames.includes(name));
            return sameName ? OSM_HIGHLIGHT_COLORS.sameName : undefined;
        },
        OSM_HIGHLIGHT_COLORS.selected,
        (street) => street.properties?.oneway === 1 || street.properties?.oneway === -1,
        reverseAgainstWay
    );
