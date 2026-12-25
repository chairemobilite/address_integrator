import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { FeatureCollection } from 'geojson';

import OsmMissingAddressTags from '../components/OsmMissingAddressTags.js';
import { request } from '../socket.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): plain elements instead
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { onClick?: () => void; disabled?: boolean; children?: React.ReactNode };
    return {
        default: ({ onClick, disabled, children }: Props) =>
            createElement('button', { onClick, disabled }, children),
    };
});
vi.mock('../socket.js', () => ({ request: vi.fn() }));

const LIST_BUTTON = 'Ajouter les codes postaux et villes manquants dans OSM…';
/** Two addresses to complete: 2 misses its three tags, and another element than the door of 4, on a street written
 * another way, its city only */
const ADDRESSES: FeatureCollection = {
    type: 'FeatureCollection',
    features: [
        {
            etiquette: '2',
            osm_id: 'node/2',
            osm_tags_manquants: ['addr:postcode', 'addr:city', 'addr:suburb'],
            ancienne_municipalite: 'Chomedey',
        },
        {
            etiquette: '4',
            osm: 'presente',
            osm_id: 'node/3',
            osm_autres_elements: [
                {
                    osm_id: 'way/4',
                    osm_tags_manquants: ['addr:city'],
                    addr_street: 'Chemin-Head',
                },
            ],
        },
    ].map((properties) => ({
        type: 'Feature',
        properties: {
            odonyme: 'Chemin Head',
            osm: 'a_completer',
            code_postal: 'G4T 6A6',
            ville: 'Grosse-Île',
            ...properties,
        },
        geometry: { type: 'Point', coordinates: [-61.5, 47.6] },
    })),
};
const TAGS_2 = {
    osmId: 'node/2',
    postcode: 'G4T 6A6',
    city: 'Grosse-Île',
    suburb: 'Chomedey',
    borough: null,
};
const TAGS_4 = {
    osmId: 'way/4',
    postcode: null,
    city: 'Grosse-Île',
    suburb: null,
    borough: null,
};

/** Answer the authorization with `authorizationUrl`, and the save with `saved` */
const mockRequests = (authorizationUrl: string | null, saved?: unknown) =>
    vi
        .mocked(request)
        .mockImplementation((event: string) =>
            Promise.resolve(event === 'osm.authorizationUrl' ? authorizationUrl : saved)
        );

/** The button for these addresses, those of a moved map being loaded when `isViewLoading` */
const button = (
    addresses: FeatureCollection,
    isViewLoading: boolean,
    onSaved = vi.fn(),
    onError = vi.fn()
) => (
    <OsmMissingAddressTags
        addresses={addresses}
        isViewLoading={isViewLoading}
        onSaved={onSaved}
        onError={onError}
    />
);
/** Render the button, click it and wait for the checkboxes: all of them, then one per element */
const openList = async (onSaved = vi.fn(), onError = vi.fn()) => {
    render(button(ADDRESSES, false, onSaved, onError));
    fireEvent.click(screen.getByText(LIST_BUTTON));
    return screen.findAllByRole<HTMLInputElement>('checkbox');
};

describe('OsmMissingAddressTags', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockReset();
    });

    test('lists the tags to add, all checked, before anything is sent', async () => {
        mockRequests(null);
        const checkboxes = await openList();
        expect(checkboxes.map((checkbox) => checkbox.checked)).toEqual([true, true, true]);
        expect(checkboxes.map((checkbox) => checkbox.parentElement?.textContent)).toEqual([
            ' Tout cocher (2 / 2)',
            ' 2 Chemin Head: addr:postcode=G4T 6A6, addr:city=Grosse-Île, addr:suburb=Chomedey',
            ' 4 Chemin Head: addr:city=Grosse-Île (addr:street à vérifier: Chemin-Head)',
        ]);
        expect(screen.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
            'https://www.openstreetmap.org/node/2',
            'https://www.openstreetmap.org/way/4',
        ]);
        expect(vi.mocked(request).mock.calls.map(([event]) => event)).toEqual([
            'osm.authorizationUrl',
        ]);
    });

    test('checks and unchecks all the elements at once', async () => {
        mockRequests(null);
        const [all, ...elements] = await openList();
        const checked = () => elements.map((checkbox) => checkbox.checked);
        fireEvent.click(all);
        expect(checked()).toEqual([false, false]);
        expect(screen.getByText<HTMLButtonElement>(/^Envoyer 0/).disabled).toBe(true);
        fireEvent.click(elements[0]);
        expect([all.checked, all.indeterminate]).toEqual([false, true]);
        fireEvent.click(all);
        expect(checked()).toEqual([true, true]);
        expect([all.checked, all.indeterminate]).toEqual([true, false]);
    });

    test.each([
        { description: 'all', unchecked: [], sent: [TAGS_2, TAGS_4], button: /^Envoyer 2/ },
        { description: 'the checked ones', unchecked: [1], sent: [TAGS_4], button: /^Envoyer 1/ },
    ])('sends the elements in one request: $description', async ({ unchecked, sent, button }) => {
        mockRequests(null, { changeset_id: 4500, added: sent.length, skipped: [] });
        const onSaved = vi.fn();
        const checkboxes = await openList(onSaved);
        unchecked.forEach((index) => fireEvent.click(checkboxes[index]));
        fireEvent.click(screen.getByText(button));
        const link = await screen.findByText('changeset/4500');
        expect(link.getAttribute('href')).toBe('https://www.openstreetmap.org/changeset/4500');
        expect(request).toHaveBeenLastCalledWith('osm.addMissingAddressTags', sent);
        expect(onSaved).toHaveBeenCalledTimes(1);
        expect(screen.queryAllByRole('checkbox')).toEqual([]);
    });

    test('follows the map view, sending nothing until its addresses are loaded', async () => {
        mockRequests(null, { changeset_id: 4500, added: 1, skipped: [] });
        const { rerender } = render(button(ADDRESSES, false));
        fireEvent.click(screen.getByText(LIST_BUTTON));
        await screen.findByText(/^Envoyer 2/);
        rerender(button(ADDRESSES, true));
        expect(screen.getByText<HTMLButtonElement>(/^Envoyer 2/).disabled).toBe(true);
        rerender(button({ ...ADDRESSES, features: ADDRESSES.features.slice(1) }, false));
        fireEvent.click(screen.getByText(/^Envoyer 1/));
        await screen.findByText('changeset/4500');
        expect(request).toHaveBeenLastCalledWith('osm.addMissingAddressTags', [TAGS_4]);
    });

    test('tells which elements were left out by the api-server', async () => {
        mockRequests(null, {
            changeset_id: null,
            added: 0,
            skipped: [{ osm_id: 'node/2', reason: 'other_value' }],
        });
        await openList();
        fireEvent.click(screen.getByText(/^Envoyer 2/));
        await screen.findByText('Rien à envoyer à OSM.');
        expect(screen.getByText('node/2').parentElement?.textContent).toBe(
            'node/2: erreur, non modifié: OSM a maintenant un autre code postal, une autre ville ou une autre ancienne municipalité'
        );
    });

    test('gives the authorization link instead of sending until the edits are authorized', async () => {
        const authorizationUrl = 'https://osm.test/oauth2/authorize?state=a';
        mockRequests(authorizationUrl);
        await openList();
        const link = screen.getByText<HTMLAnchorElement>('Autoriser les modifications dans OSM');
        expect(link.href).toBe(authorizationUrl);
        expect(screen.queryByText(/^Envoyer/)).toBeNull();
    });

    test('reports the error of a refused changeset and keeps the list', async () => {
        const error = 'OSM API: failed to upload the elements (409 Conflict)';
        vi.mocked(request).mockImplementation((event: string) =>
            event === 'osm.authorizationUrl'
                ? Promise.resolve(null)
                : Promise.reject(new Error(error))
        );
        const [onSaved, onError] = [vi.fn(), vi.fn()];
        await openList(onSaved, onError);
        fireEvent.click(screen.getByText(/^Envoyer 2/));
        await waitFor(() => expect(onError).toHaveBeenCalledWith(error));
        expect(onSaved).not.toHaveBeenCalled();
        expect(screen.getAllByRole('checkbox')).toHaveLength(3);
    });
});
