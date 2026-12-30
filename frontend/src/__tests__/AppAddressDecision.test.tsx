import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { act, cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import App from '../App.js';
import type { MatchedAddress } from '../components/MatchedAddressAttributes.js';
import { request } from '../socket.js';

/** RQA addresses without property registry address, to decide, by name of their button on the map */
const addresses: Record<string, MatchedAddress> = Object.fromEntries(
    [7, 9].map((numero) => [
        `address ${numero}`,
        {
            id_provinc: '',
            identifiant_unique_adresse: `rqa-${numero}`,
            numero,
            etiquette: String(numero),
            odonyme: 'Chemin des Caps',
            combinee: false,
            raison: 'not_in_pr',
            code: 1023,
        },
    ])
);

// jsdom provides neither WebGL (MapLibre) nor ElementInternals (Web Awesome form controls): the addresses are
// opened with buttons
vi.mock('../components/MunicipalityMap.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({
            onMatchedAddressClick,
        }: {
            onMatchedAddressClick: (address: MatchedAddress) => void;
        }) =>
            Object.entries(addresses).map(([name, address]) =>
                createElement(
                    'button',
                    { key: name, onClick: () => onMatchedAddressClick(address) },
                    name
                )
            ),
    };
});
vi.mock('../components/MunicipalitySearch.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/textarea/index.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn() }));

/** Open the address of this button on the map */
const open = (name: string) => fireEvent.click(screen.getByRole('button', { name }));

/** Menu of the decision on the open address */
const decisionMenu = () => screen.getByRole('combobox') as HTMLSelectElement;

describe('decision on an address, answered after other clicks', () => {
    /** Answer the request saving the decision */
    let answer: (result: null) => void;

    beforeEach(() => {
        localStorage.setItem('validationMode', 'addresses');
        vi.mocked(request).mockImplementation((event: string) =>
            event === 'addresses.decide'
                ? new Promise((resolve) => (answer = resolve as typeof answer))
                : Promise.resolve(
                      event === 'addresses.matchedAttributes' ? { street: null, rows: [] } : null
                  )
        );
    });
    afterEach(() => {
        cleanup();
        localStorage.clear();
    });

    test.each([
        { description: 'the same address still open', opened: [], expected: 'postpone' },
        { description: 'another address open', opened: ['address 9'], expected: '' },
        {
            description: 'the address open again',
            opened: ['address 9', 'address 7'],
            expected: 'postpone',
        },
    ])('is shown on its address only: $description', async ({ opened, expected }) => {
        render(<App />);
        open('address 7');
        fireEvent.change(decisionMenu(), { target: { value: 'postpone' } });
        opened.forEach(open);
        await act(async () => answer(null));
        expect(decisionMenu().value).toBe(expected);
    });
});
