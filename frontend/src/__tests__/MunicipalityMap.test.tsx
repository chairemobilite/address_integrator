import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import type { Geometry } from 'geojson';

import MunicipalityMap from '../components/MunicipalityMap.js';

const fitBounds = vi.hoisted(() => {
    // The map reads the view of the URL when its module is imported
    window.history.replaceState(null, '', '/45.40000/-72.73000/14.00');
    return vi.fn();
});
// jsdom has no WebGL: a map without its layers and controls
vi.mock('react-map-gl/maplibre', async (importOriginal) => {
    const { useImperativeHandle } = await import('react');
    return {
        ...(await importOriginal<object>()),
        Map: ({ ref }: { ref: React.Ref<unknown> }) => {
            useImperativeHandle(ref, () => ({ fitBounds }));
            return null;
        },
    };
});
vi.mock('../socket.js', () => ({ request: vi.fn(() => new Promise(() => {})) }));

/** Outline of a municipality, a square with its south-west corner at the longitude and latitude 45 */
const outline = (longitude: number): Geometry => ({
    type: 'Polygon',
    coordinates: [
        [
            [longitude, 45],
            [longitude + 1, 45],
            [longitude + 1, 46],
            [longitude, 46],
            [longitude, 45],
        ],
    ],
});

const mapOf = (municipalityCodes: number[], boundaries: Geometry[]) => (
    <MunicipalityMap
        municipalityCodes={municipalityCodes}
        boundaries={boundaries}
        selectable={false}
        onMunicipalityClick={vi.fn()}
        onZoomChange={vi.fn()}
        onSegmentClick={vi.fn()}
        onOsmStreetClick={vi.fn()}
        groupIds={[]}
        isGrouped={false}
        onGroup={vi.fn()}
        onRemoveFromGroup={vi.fn()}
        onDeleteGroup={vi.fn()}
        onDeselect={vi.fn()}
        onOsmDownloaded={vi.fn()}
        comparedVersion={0}
        mode="streets"
        onModeChange={vi.fn()}
        onMatchedAddressClick={vi.fn()}
        addressesVersion={0}
        onAddressMoved={vi.fn()}
        onAddressesMoveStart={vi.fn()}
        onAddressesLoaded={vi.fn()}
        onStreetsToCorrectLoaded={vi.fn()}
        onDifferingKeysLoaded={vi.fn()}
        onError={vi.fn()}
    />
);

describe('MunicipalityMap opened with a view in the URL', () => {
    // Two municipalities saved, whose outlines arrive one after the other
    let rerender: (map: React.JSX.Element) => void;
    beforeEach(() => {
        ({ rerender } = render(mapOf([1, 2], []), { reactStrictMode: true }));
        rerender(mapOf([1, 2], [outline(-73)]));
        rerender(mapOf([1, 2], [outline(-73), outline(-72)]));
    });
    afterEach(() => {
        cleanup();
        fitBounds.mockReset();
    });

    test('keeps this view when the saved municipalities are loaded', () => {
        expect(fitBounds).not.toHaveBeenCalled();
    });

    test.each([
        {
            description: 'another municipality is selected',
            codes: [1, 2, 3],
            boundaries: [outline(-73), outline(-72), outline(-71)],
            expected: [-73, 45, -70, 46],
        },
        {
            description: 'one is removed',
            codes: [2],
            boundaries: [outline(-72)],
            expected: [-72, 45, -71, 46],
        },
    ])('fits the outlines once $description', ({ codes, boundaries, expected }) => {
        fitBounds.mockClear();
        rerender(mapOf(codes, boundaries));

        expect(fitBounds).toHaveBeenCalledTimes(1);
        const [bounds] = fitBounds.mock.calls[0];
        expect(bounds.toArray().flat()).toEqual(expected);
    });

    test('fits the outline of the first municipality selected when none was saved', () => {
        cleanup();
        ({ rerender } = render(mapOf([], [])));
        rerender(mapOf([1], []));
        rerender(mapOf([1], [outline(-73)]));

        expect(fitBounds).toHaveBeenCalledTimes(1);
        const [bounds] = fitBounds.mock.calls[0];
        expect(bounds.toArray().flat()).toEqual([-73, 45, -72, 46]);
    });
});
