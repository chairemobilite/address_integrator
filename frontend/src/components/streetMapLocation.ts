import type { FeatureCollection, Point } from 'geojson';

import { request } from '../socket.js';
import { EMPTY_FEATURE_COLLECTION } from '../map/emptyFeatureCollection.js';
import {
    type MismatchedStreet,
    type NamedOsmStreet,
    type StreetDifference,
    type StreetLocation,
} from './combinedStreetModels.js';
import type { ListedStreet } from './StreetList.js';
import type { StreetNameLocation } from './StreetSearch.js';

/** Extent of all the extents */
export const unionBounds = (all: MismatchedStreet['bounds'][]): MismatchedStreet['bounds'] =>
    all.reduce(([w, s, e, n], [w2, s2, e2, n2]) => [
        Math.min(w, w2),
        Math.min(s, s2),
        Math.max(e, e2),
        Math.max(n, n2),
    ]);

/**
 * RQRR street of a listed street, by its name, else by its RQRR name
 * @param municipalityCode Code of the municipality
 * @param street Listed street
 * @returns The RQRR street, undefined when not found
 */
export const findRqrrStreet = async (
    municipalityCode: number,
    { name, rqrrName }: ListedStreet
): Promise<StreetNameLocation | undefined> => {
    const found = await request<StreetNameLocation[]>('rqrr.streetNames', {
        municipalityCodes: [municipalityCode],
        query: rqrrName,
    });
    return found.find((s) => s.name === name) ?? found.find((s) => s.name === rqrrName);
};

/**
 * First RQRR segment or OSM street of a street of the differences list differing from the other source,
 * with the extent of all of them, often away from its RQRR segments (e.g. an OSM street named like it
 * over a RQRR segment named otherwise)
 * @param municipalityCode Code of the municipality
 * @param street Listed street, by its own name when it is a section of a split street
 * @returns The difference to select, undefined when none differs
 */
export const findDifference = async (
    municipalityCode: number,
    street: ListedStreet
): Promise<StreetDifference | undefined> => {
    const name = street.splitFrom ? street.name : street.rqrrName;
    const found = await request<MismatchedStreet[]>('rqrr.mismatchedStreets', {
        municipalityCode,
        name,
    });
    if (found.length === 0) {
        return undefined;
    }
    const bounds = unionBounds(found.map((street) => street.bounds));
    return { source: found[0].source, id: found[0].id, bounds };
};

/**
 * OSM streets and property registry points of a street without RQRR segment, and their extent
 * @param municipalityCode Code of the municipality
 * @param street Listed street, with the sources to look in
 * @returns The location, undefined when the street is in neither source
 */
export const locateStreet = async (
    municipalityCode: number,
    { name, sources }: ListedStreet
): Promise<StreetLocation | undefined> => {
    const named = { municipalityCode, name };
    const [osmStreets, prAddresses] = await Promise.all([
        sources.includes('OSM')
            ? request<NamedOsmStreet[]>('osm.namedStreets', named)
            : Promise.resolve([]),
        sources.includes('PR')
            ? request<FeatureCollection<Point>>('propertyRegistry.namedStreetAddresses', named)
            : Promise.resolve(EMPTY_FEATURE_COLLECTION as FeatureCollection<Point>),
    ]);
    const all = [
        ...osmStreets.map((street) => street.bounds),
        ...prAddresses.features.map(
            ({
                geometry: {
                    coordinates: [x, y],
                },
            }) => [x, y, x, y] as MismatchedStreet['bounds']
        ),
    ];
    if (all.length === 0) {
        return undefined;
    }
    return { osmId: osmStreets[0]?.id, prAddresses, bounds: unionBounds(all) };
};

/** Columns of the municipality of an OSM street, and of each side of a RQRR segment */
const MUNICIPALITY_COLUMNS = [
    'municipality_code',
    'municipality_code_gauche',
    'municipality_code_droite',
];

/**
 * Codes of the municipalities of an OSM street or of both sides of a RQRR segment
 * @param street Source and id of the street
 * @returns The codes, none when the street no longer exists, e.g. an OSM street replaced by a download
 */
export const streetMunicipalityCodes = async ({
    source,
    id,
}: Pick<MismatchedStreet, 'source' | 'id'>): Promise<unknown[]> => {
    const event = source === 'rqrr' ? 'rqrr.roadSegment' : 'osm.street';
    const street = await request<{ attributes: [string, unknown][] } | null>(event, id);
    return (street?.attributes ?? [])
        .filter(([column]) => MUNICIPALITY_COLUMNS.includes(column))
        .map(([, code]) => code);
};
