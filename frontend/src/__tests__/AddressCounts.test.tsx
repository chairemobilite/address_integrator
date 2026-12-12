import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import AddressCounts from '../components/AddressCounts.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));

const COMBINED = {
    name: 'Rue Clemenceau',
    combined: true,
    dgeq: 22,
    pr: 31,
    rqa: 22,
    oda: null,
    qo_name: 'Rue Clemenceau',
    osm_name: null,
};

/** Text of the cells of each row of the table, header first */
const rows = () =>
    screen
        .getAllByRole('row')
        .map((row) => [...row.querySelectorAll('th, td')].map((cell) => cell.textContent));

describe('AddressCounts', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockReset();
    });

    test('shows the sources of the combined street, those without addresses by a mark', async () => {
        vi.mocked(request).mockResolvedValue([COMBINED]);
        render(<AddressCounts source="rqrr" id={12} onError={vi.fn()} />);
        const name = await screen.findByText('Rue Clemenceau');
        expect(request).toHaveBeenCalledWith('combinedStreets.addressCounts', {
            source: 'rqrr',
            id: 12,
        });
        expect(rows()).toEqual([
            ['Adresses', 'QO', 'OSM', 'DGEQ', 'PR', 'RQA', 'ODA'],
            ['Rue Clemenceau', '✓', '—', '22', '31', '22', '?'],
        ]);
        // The name in the source is the tooltip of its mark
        expect(name.nextElementSibling?.getAttribute('title')).toBe('Rue Clemenceau');
    });

    test('shows nothing for a street without name', async () => {
        vi.mocked(request).mockResolvedValue([]);
        const { container } = render(<AddressCounts source="osm" id={12} onError={vi.fn()} />);
        await vi.waitFor(() => expect(request).toHaveBeenCalledTimes(1));
        expect(container.textContent).toBe('');
    });
});
