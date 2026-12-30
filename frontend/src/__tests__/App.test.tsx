import React from 'react';
import { afterEach, beforeEach, describe, test, expect, vi } from 'vitest';
import { act, cleanup, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { Geometry } from 'geojson';
import App from '../App.js';
import type MunicipalityMap from '../components/MunicipalityMap.js';
import type { Municipality } from '../components/MunicipalitySearch.js';
import { request } from '../socket.js';

/** Properties given to the map at its last render, to read what it shows and to act on it */
const map = vi.hoisted(() => ({ props: {} as React.ComponentProps<typeof MunicipalityMap> }));

// jsdom provides neither WebGL (MapLibre) nor ElementInternals (Web Awesome form controls)
vi.mock('../components/MunicipalityMap.js', () => ({
    default: (props: typeof map.props) => {
        map.props = props;
        return null;
    },
}));
vi.mock('../components/MunicipalitySearch.js', () => ({ default: () => null }));
vi.mock('../components/StreetSearch.js', () => ({ default: () => null }));
vi.mock('../components/CombinedStreets.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn() }));

const GRANBY: Municipality = { id: 1, code_int: 47017, name: 'Granby' };
const OUTLINE: Geometry = { type: 'Polygon', coordinates: [] };

describe('App', () => {
    beforeEach(() => {
        vi.mocked(request).mockReset();
        localStorage.clear();
    });
    afterEach(cleanup);

    test('renders without crashing', () => {
        render(<App />);
        expect(screen.getByText(/Validateur d'odonymes et d'adresses/i)).toBeDefined();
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
});
