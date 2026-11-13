import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { Feature, Point } from 'geojson';

import AddressValidation from '../components/AddressValidation.js';
import { request } from '../socket.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): a plain button
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({ children, onClick }: React.ComponentProps<'button'>) =>
            createElement('button', { onClick }, children),
    };
});
vi.mock('../components/CopyGeojsonButton.js', () => ({ default: () => null }));
vi.mock('../components/PrReportsSqlDialog.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn() }));

const MUNICIPALITY_CODE = 1042;
const CHECK_BUTTON = 'Vérifier toute la municipalité';
const CHECK_MARK_TITLE = 'Aucune adresse à valider dans la municipalité';
const COUNT_LABEL = /Adresses à valider dans la municipalité/;

/** Address left to validate outside the view */
const firstToValidate: Feature<Point> = {
    type: 'Feature',
    properties: { combinee: false, numero: 12, odonyme: 'Chemin Head', code: MUNICIPALITY_CODE },
    geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
};

describe('AddressValidation: check of the whole municipality', () => {
    const onOpen = vi.fn();
    /** The address validation of the municipality on this version of the addresses */
    const validation = (addressesVersion: number) => (
        <AddressValidation
            municipalityCode={MUNICIPALITY_CODE}
            municipalityName="Grosse-Île"
            onLocate={vi.fn()}
            onOpen={onOpen}
            onDecisionChange={vi.fn()}
            addressesVersion={addressesVersion}
            onError={vi.fn()}
        />
    );
    beforeEach(() => {
        vi.mocked(request).mockReset();
        onOpen.mockClear();
    });
    afterEach(cleanup);

    test('shows a check mark when no address is left to validate', async () => {
        vi.mocked(request).mockResolvedValueOnce({ count: 0, first: null });
        render(validation(0));
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        expect(await screen.findByTitle(CHECK_MARK_TITLE)).toBeTruthy();
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.toValidate', MUNICIPALITY_CODE],
        ]);
        expect(screen.queryByText(COUNT_LABEL)).toBeNull();
        expect(onOpen).not.toHaveBeenCalled();
    });

    test('shows the number of addresses left to validate and opens the first one', async () => {
        vi.mocked(request).mockResolvedValueOnce({ count: 2, first: firstToValidate });
        render(validation(0));
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        const count = await screen.findByText(COUNT_LABEL);
        expect(count.textContent).toEqual('Adresses à valider dans la municipalité : 2');
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
        expect(onOpen.mock.calls).toEqual([[firstToValidate]]);
    });

    test('removes the check mark after a decision on an address', async () => {
        vi.mocked(request).mockResolvedValueOnce({ count: 0, first: null });
        const { rerender } = render(validation(0));
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        await screen.findByTitle(CHECK_MARK_TITLE);
        rerender(validation(1));
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
    });
});
