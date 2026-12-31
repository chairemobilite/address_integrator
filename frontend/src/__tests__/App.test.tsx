import React from 'react';
import { afterEach, beforeEach, describe, test, expect, vi } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { Geometry } from 'geojson';
import App from '../App.js';
import type CombinedStreets from '../components/CombinedStreets.js';
import type MunicipalityMap from '../components/MunicipalityMap.js';
import type { Municipality } from '../components/MunicipalitySearch.js';
import type { MatchedAddress } from '../components/MatchedAddressAttributes.js';
import { request } from '../socket.js';

/** Properties given to the map at its last render, to read what it shows and to act on it */
const map = vi.hoisted(() => ({ props: {} as React.ComponentProps<typeof MunicipalityMap> }));
/** Codes of the municipalities given to the map at each render */
const renderedCodes = vi.hoisted((): number[][] => []);
/** Properties given to the streets panel of each municipality at its last render, by municipality code */
const panels = vi.hoisted(
    () => ({}) as Record<number, React.ComponentProps<typeof CombinedStreets>>
);

// jsdom provides neither WebGL (MapLibre) nor ElementInternals (Web Awesome form controls)
vi.mock('../components/MunicipalityMap.js', () => ({
    default: (props: typeof map.props) => {
        map.props = props;
        renderedCodes.push(props.municipalityCodes);
        return null;
    },
}));
vi.mock('../components/MunicipalitySearch.js', () => ({ default: () => null }));
vi.mock('../components/StreetSearch.js', () => ({ default: () => null }));
vi.mock('../components/CombinedStreets.js', () => ({
    default: (props: (typeof panels)[number]) => {
        panels[props.municipalityCode] = props;
        return null;
    },
}));
vi.mock('../components/AddressValidation.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({ children, onClick }: React.ComponentProps<'button'>) =>
            createElement('button', { onClick }, children),
    };
});
vi.mock('../socket.js', () => ({ request: vi.fn() }));

const GRANBY: Municipality = { id: 1, code_int: 47017, name: 'Granby' };
const BROMONT: Municipality = { id: 2, code_int: 46078, name: 'Bromont' };
const OUTLINE: Geometry = { type: 'Polygon', coordinates: [] };

describe('App', () => {
    beforeEach(() => {
        vi.mocked(request).mockReset();
        localStorage.clear();
        renderedCodes.length = 0;
    });
    afterEach(cleanup);

    test('renders without crashing', () => {
        render(<App />);
        expect(screen.getByText(/Validateur d'odonymes et d'adresses/i)).toBeDefined();
    });

    test.each([
        {
            description: 'saved',
            saved: JSON.stringify([GRANBY, BROMONT]),
            expected: [47017, 46078],
        },
        { description: 'none saved', saved: undefined, expected: [] },
        { description: 'not a list', saved: '{}', expected: [] },
        { description: 'not JSON', saved: '[', expected: [] },
    ])('the map is opened with the saved municipalities: $description', ({ saved, expected }) => {
        vi.mocked(request).mockImplementation(() => new Promise(() => {}));
        if (saved !== undefined) {
            localStorage.setItem('selectedMunicipalities', saved);
        }
        render(<App />);

        expect(renderedCodes[0]).toEqual(expected);
    });

    test('the message of an error is shown until it is closed', () => {
        render(<App />);
        act(() => map.props.onError('Address not found'));
        expect(screen.queryByText('Address not found')).not.toBeNull();
        fireEvent.click(screen.getByRole('button', { name: 'Fermer' }));

        expect(screen.queryByText('Address not found')).toBeNull();
    });

    test('a municipality removed before its outline arrives is not outlined', async () => {
        let sendOutline: (outline: Geometry) => void = () => {};
        vi.mocked(request).mockImplementation((event) =>
            event === 'municipalities.boundary'
                ? new Promise((resolve) => {
                      sendOutline = resolve as typeof sendOutline;
                  })
                : Promise.resolve([])
        );
        localStorage.setItem('selectedMunicipalities', JSON.stringify([GRANBY]));
        render(<App />);
        act(() => map.props.onMunicipalityClick(GRANBY, true));
        await act(async () => sendOutline(OUTLINE));

        expect(map.props.municipalityCodes).toEqual([]);
        expect(map.props.boundaries).toEqual([]);
    });

    describe('with Granby and Bromont selected', () => {
        /** Removals with what is left of the data of Granby */
        const REMOVALS = [
            { removed: GRANBY, isKept: false },
            { removed: BROMONT, isKept: true },
        ];
        const openPage = () => {
            localStorage.setItem('selectedMunicipalities', JSON.stringify([GRANBY, BROMONT]));
            render(<App />);
        };
        const remove = (municipality: Municipality) =>
            act(async () => map.props.onMunicipalityClick(municipality, true));
        beforeEach(() => {
            // Everything stays loading, except what a test answers
            vi.mocked(request).mockImplementation(() => new Promise(() => {}));
        });

        test.each(REMOVALS)(
            'the report of Granby open is kept when $removed.name is removed: $isKept',
            async ({ removed, isKept }) => {
                openPage();
                fireEvent.click(screen.getByText('Rapport de Granby'));
                expect(screen.queryByText('Préparation du rapport de Granby…')).not.toBeNull();
                await remove(removed);

                expect(screen.queryByText('Préparation du rapport de Granby…') !== null).toBe(
                    isKept
                );
            }
        );

        test.each(REMOVALS)(
            'the address of Granby selected is kept when $removed.name is removed: $isKept',
            async ({ removed, isKept }) => {
                localStorage.setItem('validationMode', 'addresses');
                openPage();
                const address: MatchedAddress = {
                    id_provinc: '1',
                    numero: 8,
                    odonyme: 'Rue les Pins',
                    combinee: true,
                    code: GRANBY.code_int,
                };
                act(() => map.props.onMatchedAddressClick(address));
                expect(screen.queryByText('Rue les Pins', { exact: false })).not.toBeNull();
                await remove(removed);

                expect(screen.queryByText('Rue les Pins', { exact: false }) !== null).toBe(isKept);
            }
        );

        test.each([
            { street: 'segment of Granby', codes: [47017, 47017], removed: GRANBY, isKept: false },
            { street: 'segment of Granby', codes: [47017, 47017], removed: BROMONT, isKept: true },
            { street: 'segment of both', codes: [47017, 46078], removed: GRANBY, isKept: true },
            // Street of an address of the map view, whose municipality may not be selected
            { street: 'segment of Waterloo', codes: [47025, 47025], removed: GRANBY, isKept: true },
            { street: 'OSM street of Granby', codes: [47017], removed: GRANBY, isKept: false },
            { street: 'OSM street of Granby', codes: [47017], removed: BROMONT, isKept: true },
        ])(
            'the $street selected is kept when $removed.name is removed: $isKept',
            async ({ codes, removed, isKept }) => {
                const isOsm = codes.length === 1;
                const columns = isOsm
                    ? ['municipality_code']
                    : ['municipality_code_gauche', 'municipality_code_droite'];
                const attributes = [['id', 12], ...columns.map((column, i) => [column, codes[i]])];
                vi.mocked(request).mockImplementation((event) =>
                    event === (isOsm ? 'osm.street' : 'rqrr.roadSegment')
                        ? Promise.resolve({ attributes, streets: [] })
                        : new Promise(() => {})
                );
                openPage();
                const { onOsmStreetClick, onSegmentClick } = map.props;
                await act(async () => (isOsm ? onOsmStreetClick : onSegmentClick)(12, false));
                await remove(removed);

                const { selectedOsmStreetId, selectedSegmentId } = map.props;
                expect(isOsm ? selectedOsmStreetId : selectedSegmentId).toBe(
                    isKept ? 12 : undefined
                );
            }
        );

        test('a street selected after the removal is kept', async () => {
            let sendSegment: (segment: unknown) => void = () => {};
            openPage();
            await act(async () => map.props.onSegmentClick(12, false));
            vi.mocked(request).mockImplementation((_event, id) =>
                id === 12
                    ? new Promise((resolve) => {
                          sendSegment = resolve as typeof sendSegment;
                      })
                    : new Promise(() => {})
            );
            await remove(GRANBY);
            await act(async () => map.props.onSegmentClick(13, false));
            await act(async () =>
                sendSegment({ attributes: [['municipality_code_gauche', 47017]], streets: [] })
            );

            expect(map.props.selectedSegmentId).toBe(13);
        });

        test.each(REMOVALS)(
            'the property registry points of a street of Granby are kept when $removed.name is removed: $isKept',
            async ({ removed, isKept }) => {
                openPage();
                const prAddresses = { type: 'FeatureCollection' as const, features: [] };
                act(() =>
                    panels[GRANBY.code_int].onLocate({ prAddresses, bounds: [-73, 45, -72, 46] })
                );
                expect(map.props.namedPrAddresses).toBe(prAddresses);
                await remove(removed);

                expect(map.props.namedPrAddresses).toBe(isKept ? prAddresses : undefined);
            }
        );

        test('the OSM download of a removed municipality is no longer shown', async () => {
            openPage();
            act(() =>
                map.props.onOsmDownloaded([
                    { municipalityCode: GRANBY.code_int, addresses: 5 },
                    { municipalityCode: BROMONT.code_int, addresses: 7 },
                ])
            );
            const downloaded = () => screen.queryByText(/^Téléchargés d’OSM/)?.textContent;
            expect(downloaded()).toBe('Téléchargés d’OSM: 5 adresses (47017), 7 adresses (46078)');
            await remove(GRANBY);
            expect(downloaded()).toBe('Téléchargés d’OSM: 7 adresses (46078)');
            await remove(BROMONT);
            expect(downloaded()).toBeUndefined();
        });
    });
});
