import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { Feature, FeatureCollection, Point } from 'geojson';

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
const CHECK_BUTTON = 'Prochaine dans toute la municipalité';
const CHECK_MARK_TITLE = 'Aucune adresse à valider dans la municipalité';
const COUNT_LABEL = /Adresses à valider dans la municipalité/;

/** Address left to validate outside the view */
const nextToValidate: Feature<Point> = {
    type: 'Feature',
    properties: { combinee: false, numero: 12, odonyme: 'Chemin Head', code: MUNICIPALITY_CODE },
    geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
};

describe('AddressValidation: check of the whole municipality', () => {
    const onOpen = vi.fn();
    /** The address validation of the municipality on this version of the addresses, with this address open */
    const validation = (addressesVersion: number, openAddress?: Record<string, unknown>) => (
        <AddressValidation
            municipalityCode={MUNICIPALITY_CODE}
            municipalityName="Grosse-Île"
            isViewLoading={false}
            onLocate={vi.fn()}
            openAddress={openAddress}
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
        vi.mocked(request).mockResolvedValueOnce({ count: 0, next: null });
        render(validation(0));
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        expect(await screen.findByTitle(CHECK_MARK_TITLE)).toBeTruthy();
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.toValidate', { municipalityCode: MUNICIPALITY_CODE, open: undefined }],
        ]);
        expect(screen.queryByText(COUNT_LABEL)).toBeNull();
        expect(onOpen).not.toHaveBeenCalled();
    });

    test('shows the number of addresses left to validate and opens the one after the open one', async () => {
        vi.mocked(request).mockResolvedValueOnce({ count: 2, next: nextToValidate });
        const open = { id_provinc: '1', numero: 10, etiquette: '10', odonyme: 'Chemin Head' };
        render(validation(0, open));
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        const count = await screen.findByText(COUNT_LABEL);
        expect(count.textContent).toEqual('Adresses à valider dans la municipalité: 2');
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
        expect(onOpen.mock.calls).toEqual([[nextToValidate]]);
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.toValidate', { municipalityCode: MUNICIPALITY_CODE, open }],
        ]);
    });

    test('removes the check mark after a decision on an address', async () => {
        vi.mocked(request).mockResolvedValueOnce({ count: 0, next: null });
        const { rerender } = render(validation(0));
        fireEvent.click(screen.getByText(CHECK_BUTTON));
        await screen.findByTitle(CHECK_MARK_TITLE);
        rerender(validation(1));
        expect(screen.queryByTitle(CHECK_MARK_TITLE)).toBeNull();
    });
});

describe('AddressValidation: lists of the addresses in view', () => {
    afterEach(cleanup);

    /** Address not combined of the municipality, with a decision or a report */
    const address = (numero: number, properties: { [name: string]: unknown }): Feature<Point> => ({
        type: 'Feature',
        properties: {
            combinee: false,
            numero,
            odonyme: 'Chemin Head',
            code: MUNICIPALITY_CODE,
            ...properties,
        },
        geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
    });

    test('lists an address only reported apart from those to validate', () => {
        const addresses: FeatureCollection = {
            type: 'FeatureCollection',
            features: [
                address(1, { decision: null }),
                address(2, { decision: 'ignore' }),
                address(3, { decision: 'postpone' }),
                address(4, { decision: null, signalee: true }),
                address(5, { decision: null, signalee_mamh: true }),
                address(6, { decision: 'ignore', signalee: true }),
            ],
        };
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={addresses}
                onLocate={vi.fn()}
                onOpen={vi.fn()}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        expect(
            screen.getAllByRole('heading', { level: 3 }).map((heading) => heading.textContent)
        ).toEqual([
            'Non combinées dans la vue (1)',
            'Ignorées dans la vue (2)',
            'Reportées dans la vue (1)',
            'Signalées dans la vue (2)',
        ]);
    });

    test.each([
        { description: 'ignored by hand', properties: { decision: 'ignore' }, cancellable: true },
        {
            description: 'ignored automatically',
            properties: { decision: 'ignore', ignoree_auto: true },
            cancellable: false,
        },
    ])('opens a decided address from its list: $description', ({ properties, cancellable }) => {
        const onOpen = vi.fn();
        const ignored = address(2, properties);
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{ type: 'FeatureCollection', features: [ignored] }}
                onLocate={vi.fn()}
                onOpen={onOpen}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        expect(screen.queryAllByRole('button', { name: 'Annuler' })).toHaveLength(
            cancellable ? 1 : 0
        );
        fireEvent.click(screen.getByRole('button', { name: 'Ouvrir' }));
        expect(onOpen).toHaveBeenCalledWith(ignored);
    });

    test.each([
        {
            description: 'ignored: its reports and its moved point are kept',
            properties: { decision: 'ignore', signalee: true },
            event: 'addresses.undoAction',
        },
        {
            description: 'postponed: its reports and its moved point are kept',
            properties: { decision: 'postpone', signalee: true },
            event: 'addresses.undoAction',
        },
        {
            description: 'only reported: its whole decision is deleted',
            properties: { decision: null, signalee: true },
            event: 'addresses.undoDecision',
        },
    ])('cancels the decision of an address $description', ({ properties, event }) => {
        vi.mocked(request).mockReset().mockResolvedValueOnce(undefined);
        const decided = address(2, { id_provinc: '1', ...properties });
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{ type: 'FeatureCollection', features: [decided] }}
                onLocate={vi.fn()}
                onOpen={vi.fn()}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        fireEvent.click(screen.getByRole('button', { name: 'Annuler' }));
        expect(vi.mocked(request).mock.calls).toEqual([
            [event, { source: 'pr', id_provinc: '1', numero: 2, odonyme: 'Chemin Head' }],
        ]);
    });

    test('lists each address with its civic suffix and its unit', () => {
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{
                    type: 'FeatureCollection',
                    features: [
                        address(9, { decision: 'postpone' }),
                        address(9, { decision: 'postpone', etiquette: '2-9' }),
                        address(9, { decision: null, etiquette: '9A' }),
                    ],
                }}
                onLocate={vi.fn()}
                onOpen={vi.fn()}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        expect(
            screen
                .getAllByRole('button', { name: /Chemin Head$/ })
                .map((button) => button.textContent)
        ).toEqual(['9A Chemin Head', '9 Chemin Head', '2-9 Chemin Head']);
    });

    test('lists the combined addresses on several OSM points, with their OSM points', () => {
        const onOpen = vi.fn();
        const duplicate = address(8, {
            combinee: true,
            etiquette: '8',
            osm: 'doublon_osm',
            osm_doublons: ['node/1', 'node/2'],
        });
        const addresses: FeatureCollection = {
            type: 'FeatureCollection',
            features: [
                duplicate,
                address(9, { combinee: true, etiquette: '9', osm: 'presente' }),
                // Of another municipality
                address(10, { combinee: true, etiquette: '10', osm: 'doublon_osm', code: 1 }),
            ],
        };
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={addresses}
                onLocate={vi.fn()}
                onOpen={onOpen}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        expect(
            screen.getByRole('heading', { name: 'Doublons OSM à corriger dans la vue (1)' })
        ).toBeTruthy();
        expect(screen.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
            'https://www.openstreetmap.org/node/1',
            'https://www.openstreetmap.org/node/2',
        ]);
        fireEvent.click(screen.getByRole('button', { name: '8 Chemin Head' }));
        expect(onOpen).toHaveBeenCalledWith(duplicate);
    });

    test('lists the combined addresses whose OSM address has another postal code or city', () => {
        const onOpen = vi.fn();
        const other = address(8, {
            combinee: true,
            etiquette: '8',
            osm: 'a_completer',
            osm_id: 'node/1',
            osm_code_postal: 'G4T 9Z9',
            code_postal: 'G4T 6A6',
            osm_ville: 'Fatima',
            ville: 'Grosse-Île',
        });
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{ type: 'FeatureCollection', features: [other] }}
                onLocate={vi.fn()}
                onOpen={onOpen}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        expect(
            screen.getByRole('heading', {
                name: 'Erreurs de code postal, de ville ou d’ancienne municipalité OSM dans la vue (1)',
            })
        ).toBeTruthy();
        const note = screen.getByRole('link', { name: 'node/1' }).parentElement?.textContent;
        for (const value of ['G4T 9Z9', 'G4T 6A6', 'Fatima', 'Grosse-Île']) {
            expect(note).toContain(value);
        }
        fireEvent.click(screen.getByRole('button', { name: '8 Chemin Head' }));
        expect(onOpen).toHaveBeenCalledWith(other);
    });

    test.each([
        { description: 'on several OSM points', osm: 'doublon_osm', opened: true },
        { description: 'on an OSM point too far', osm: 'a_corriger', opened: true },
        { description: 'on another section of its street', osm: 'autre_section', opened: true },
        { description: 'to complete in OSM', osm: 'a_completer', opened: true },
        { description: 'in OSM', osm: 'presente', opened: false },
        {
            description: 'in OSM, far from its RQA point',
            osm: 'presente',
            osm_a_verifier: true,
            opened: true,
        },
        { description: 'to add in OSM', osm: 'absente', opened: false },
    ])('next address to validate: combined address $description', ({ opened, ...status }) => {
        const onOpen = vi.fn();
        const combined = address(8, { combinee: true, etiquette: '8', ...status });
        render(
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{ type: 'FeatureCollection', features: [combined] }}
                onLocate={vi.fn()}
                onOpen={onOpen}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        fireEvent.click(screen.getByRole('button', { name: 'Prochaine adresse à valider' }));
        expect(onOpen.mock.calls).toEqual(opened ? [[combined]] : []);
    });

    test('next address to validate: from those of the view again after the last one', () => {
        const onOpen = vi.fn();
        const [south, middle, north] = [1, 3, 5].map((numero) => ({
            ...address(numero, { decision: null }),
            geometry: { type: 'Point' as const, coordinates: [-61.5, 47.6 + numero / 1000] },
        }));
        const validation = (inView: Feature<Point>[], open?: Feature<Point>) => (
            <AddressValidation
                municipalityCode={MUNICIPALITY_CODE}
                municipalityName="Grosse-Île"
                isViewLoading={false}
                addresses={{ type: 'FeatureCollection', features: inView }}
                onLocate={vi.fn()}
                openAddress={open?.properties ?? undefined}
                onOpen={onOpen}
                onDecisionChange={vi.fn()}
                addressesVersion={0}
                onError={vi.fn()}
            />
        );
        // The view zooms in on each opened address: the first one, out of it, may have got a decision since
        const { rerender } = render(validation([south, middle, north]));
        const steps = [
            { inView: [south, middle, north], open: undefined, expected: south },
            { inView: [south, middle], open: south, expected: middle },
            { inView: [middle, north], open: middle, expected: north },
            { inView: [middle, north], open: north, expected: middle },
        ];
        for (const { inView, open, expected } of steps) {
            rerender(validation(inView, open));
            fireEvent.click(screen.getByRole('button', { name: 'Prochaine adresse à valider' }));
            expect(onOpen).toHaveBeenLastCalledWith(expected);
        }
    });
});
