import { beforeEach, describe, expect, test, vi } from 'vitest';

import { request } from '../socket.js';
import {
    findDifference,
    findRqrrStreet,
    locateStreet,
    unionBounds,
} from '../components/streetMapLocation.js';
import type { ListedStreet } from '../components/StreetList.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));
const mockedRequest = vi.mocked(request);

const listed = (street: Partial<ListedStreet>): ListedStreet => ({
    key: 'rue des pins',
    name: 'Rue des Pins',
    rqrrName: 'Rue des Pins',
    sources: [],
    ...street,
});

beforeEach(() => mockedRequest.mockReset());

test('unionBounds', () => {
    expect(
        unionBounds([
            [-73, 45, -72, 46],
            [-74, 45.5, -72.5, 47],
        ])
    ).toEqual([-74, 45, -72, 47]);
});

describe('findRqrrStreet', () => {
    test.each([
        ['by its name', ['Rue des Pins (Nord)', 'Rue des Pins'], 'Rue des Pins (Nord)'],
        ['else by its RQRR name', ['Rue des Pins'], 'Rue des Pins'],
        ['undefined when not found', ['Rue des Érables'], undefined],
    ])('%s', async (_, names, expected) => {
        mockedRequest.mockResolvedValue(names.map((name) => ({ name })));
        const found = await findRqrrStreet(1, listed({ name: 'Rue des Pins (Nord)' }));
        expect(found?.name).toBe(expected);
    });
});

describe('findDifference', () => {
    test.each([
        [
            'first difference and extent of all',
            [
                { source: 'osm', id: 7, bounds: [0, 0, 1, 1] },
                { source: 'rqrr', id: 8, bounds: [1, 1, 2, 2] },
            ],
            { source: 'osm', id: 7, bounds: [0, 0, 2, 2] },
        ],
        ['undefined without difference', [], undefined],
    ])('%s', async (_, found, expected) => {
        mockedRequest.mockResolvedValue(found);
        expect(await findDifference(1, listed({}))).toEqual(expected);
    });

    test.each([
        ['a section by its own name', 'rue des pins', 'Rue des Pins (Nord)'],
        ['a street by its RQRR name', null, 'Rue des Pins'],
    ])('%s', async (_, splitFrom, name) => {
        mockedRequest.mockResolvedValue([]);
        await findDifference(1, listed({ name: 'Rue des Pins (Nord)', splitFrom }));
        expect(mockedRequest).toHaveBeenCalledWith('rqrr.mismatchedStreets', {
            municipalityCode: 1,
            name,
        });
    });
});

describe('locateStreet', () => {
    const prAddresses = {
        type: 'FeatureCollection',
        features: [
            { type: 'Feature', properties: {}, geometry: { type: 'Point', coordinates: [3, 4] } },
        ],
    };
    test.each([
        [
            'OSM streets and property registry points',
            ['OSM', 'PR'],
            { osmId: 5, bounds: [0, 0, 3, 4] },
        ],
        ['only the requested sources', ['PR'], { osmId: undefined, bounds: [3, 4, 3, 4] }],
        ['undefined in neither source', [], undefined],
    ])('%s', async (_, sources, expected) => {
        mockedRequest.mockImplementation((event: string) =>
            Promise.resolve(
                event === 'osm.namedStreets' ? [{ id: 5, bounds: [0, 0, 1, 1] }] : prAddresses
            )
        );
        const location = await locateStreet(1, listed({ sources }));
        expect(location && { osmId: location.osmId, bounds: location.bounds }).toEqual(expected);
    });
});
