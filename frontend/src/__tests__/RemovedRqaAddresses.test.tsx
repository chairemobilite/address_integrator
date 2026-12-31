import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';

import RemovedRqaAddresses from '../components/RemovedRqaAddresses.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));
vi.mock('../components/MapToggleControl.js', () => ({
    default: ({ title, active, onChange }: Record<string, unknown>) => (
        <button onClick={() => (onChange as (active: boolean) => void)(!active)}>
            {title as string}
        </button>
    ),
}));
// jsdom has no WebGL: the civic numbers of the points instead of their layers
vi.mock('../components/StreetAddresses.js', () => ({
    AddressPoints: ({
        addresses,
    }: {
        addresses?: { features: { properties: { etiquette: string } }[] };
    }) => (
        <ul>
            {addresses?.features.map(({ properties }) => (
                <li key={properties.etiquette}>{properties.etiquette}</li>
            ))}
        </ul>
    ),
}));

const points = () => screen.queryAllByRole('listitem').map((item) => item.textContent);
const button = () => screen.getByRole('button');

describe('RemovedRqaAddresses', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockReset();
    });

    test('loads the addresses of the municipalities when shown, hidden by default', async () => {
        vi.mocked(request).mockImplementation(async (_event, code) => ({
            type: 'FeatureCollection',
            features: [{ properties: { etiquette: `address of ${code}` } }],
        }));
        render(<RemovedRqaAddresses municipalityCodes={[98760, 98761]} onError={vi.fn()} />);
        expect(request).not.toHaveBeenCalled();

        expect(button().textContent).toMatch(/^Afficher les adresses retirées du RQA/);
        fireEvent.click(button());
        await waitFor(() => expect(points()).toEqual(['address of 98760', 'address of 98761']));
        expect(request).toHaveBeenCalledWith('rqa.removedAddresses', 98760);

        expect(button().textContent).toEqual('Cacher les adresses retirées du RQA');
        fireEvent.click(button());
        expect(points()).toEqual([]);
    });

    test('reports a failed request', async () => {
        vi.mocked(request).mockRejectedValue(new Error('failed'));
        const onError = vi.fn();
        render(<RemovedRqaAddresses municipalityCodes={[98760]} onError={onError} />);
        fireEvent.click(button());
        await waitFor(() => expect(onError).toHaveBeenCalledWith('failed'));
    });
});
