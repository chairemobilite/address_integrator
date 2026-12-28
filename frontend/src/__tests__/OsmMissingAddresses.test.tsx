import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import type { FeatureCollection, GeoJsonProperties } from 'geojson';

import OsmMissingAddresses, { MIN_UNLISTED_ADDRESSES } from '../components/OsmMissingAddresses.js';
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

const LIST_BUTTON = 'Ajouter les adresses manquantes de la vue dans OSM…';
const MUNICIPALITY_CODE = 65005;

/** Addresses missing from OSM, each on its own point, numbered from 1 */
const missingAddresses = (
    count: number,
    ...others: NonNullable<GeoJsonProperties>[]
): FeatureCollection => ({
    type: 'FeatureCollection',
    features: [...Array.from({ length: count }, () => ({})), ...others].map(
        (properties, index) => ({
            type: 'Feature',
            properties: {
                combinee: true,
                osm: 'absente',
                ajout_osm: 'noeud',
                numero: index + 1,
                rue: 'Rue A (Chomedey)',
                code_postal: 'H7W 1A1',
                ville: 'Laval',
                ...properties,
            },
            geometry: { type: 'Point', coordinates: [-73.7 + index / 1000, 45.5] },
        })
    ),
});
/** Node sent for the address of `missingAddresses` with the civic number */
const node = (numero: number) => ({
    lon: -73.7 + (numero - 1) / 1000,
    lat: 45.5,
    tags: {
        'addr:housenumber': String(numero),
        'addr:street': 'Rue A',
        'addr:postcode': 'H7W 1A1',
        'addr:city': 'Laval',
    },
});
const SAVED = {
    changeset_id: 4500,
    added: 2,
    already_in_osm: [],
    not_on_door: [],
    is_downloaded: true,
};

/** Answer the authorization with `authorizationUrl`, and the save with `saved` */
const mockRequests = (authorizationUrl: string | null, saved?: unknown) =>
    vi
        .mocked(request)
        .mockImplementation((event: string) =>
            Promise.resolve(event === 'osm.authorizationUrl' ? authorizationUrl : saved)
        );

/** Render the button, click it and wait for the confirmation
 * @returns Function changing the addresses, as when the map is moved, and whether those of the view are loading */
const openList = async (addresses: FeatureCollection, onSaved = vi.fn(), onError = vi.fn()) => {
    const button = (inView: FeatureCollection, isViewLoading: boolean) => (
        <OsmMissingAddresses
            municipalityCode={MUNICIPALITY_CODE}
            addresses={inView}
            isViewLoading={isViewLoading}
            onSaved={onSaved}
            onError={onError}
        />
    );
    const { rerender } = render(button(addresses, false));
    fireEvent.click(screen.getByText(LIST_BUTTON));
    await screen.findByText('Annuler');
    return (inView: FeatureCollection, isViewLoading: boolean) =>
        rerender(button(inView, isViewLoading));
};

describe('OsmMissingAddresses', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockReset();
    });

    test('lists the addresses, all checked, before anything is sent', async () => {
        mockRequests(null);
        await openList(missingAddresses(2));
        const checkboxes = screen.getAllByRole<HTMLInputElement>('checkbox');
        expect(checkboxes.map((checkbox) => checkbox.checked)).toEqual([true, true, true]);
        expect(checkboxes.map((checkbox) => checkbox.parentElement?.textContent)).toEqual([
            ' Tout cocher (2 / 2)',
            ' 1 Rue A: addr:postcode=H7W 1A1, addr:city=Laval',
            ' 2 Rue A: addr:postcode=H7W 1A1, addr:city=Laval',
        ]);
        expect(vi.mocked(request).mock.calls.map(([event]) => event)).toEqual([
            'osm.authorizationUrl',
        ]);
    });

    test.each([
        { description: 'just below the limit', count: MIN_UNLISTED_ADDRESSES - 1, isListed: true },
        { description: 'at the limit', count: MIN_UNLISTED_ADDRESSES, isListed: false },
    ])('lists or only counts the addresses: $description', async ({ count, isListed }) => {
        mockRequests(null, { ...SAVED, added: count });
        await openList(missingAddresses(count));
        expect(screen.queryAllByRole('checkbox')).toHaveLength(isListed ? count + 1 : 0);
        expect(screen.queryByText(`${count} adresses seront ajoutées dans OSM.`) === null).toBe(
            isListed
        );
        fireEvent.click(screen.getByText(`Envoyer ${count} adresses à OSM`));
        await screen.findByText('changeset/4500');
        expect(request).toHaveBeenLastCalledWith('osm.addAddresses', {
            municipalityCode: MUNICIPALITY_CODE,
            nodes: Array.from({ length: count }, (_, index) => node(index + 1)),
        });
    });

    test('sends the checked addresses only', async () => {
        mockRequests(null, { ...SAVED, added: 1 });
        const onSaved = vi.fn();
        await openList(missingAddresses(2), onSaved);
        fireEvent.click(screen.getAllByRole('checkbox')[1]);
        fireEvent.click(screen.getByText('Envoyer 1 adresse à OSM'));
        const link = await screen.findByText('changeset/4500');
        expect(link.getAttribute('href')).toBe('https://www.openstreetmap.org/changeset/4500');
        expect(request).toHaveBeenLastCalledWith('osm.addAddresses', {
            municipalityCode: MUNICIPALITY_CODE,
            nodes: [node(2)],
        });
        expect(onSaved).toHaveBeenCalledTimes(1);
    });

    test('follows the map view, an unchecked address staying unchecked', async () => {
        mockRequests(null, { ...SAVED, added: 1 });
        const all = missingAddresses(3);
        const firstTwo = { ...all, features: all.features.slice(0, 2) };
        const changeView = await openList(all);
        fireEvent.click(screen.getAllByRole('checkbox')[1]);
        screen.getByText('Envoyer 2 adresses à OSM');
        changeView(firstTwo, false);
        screen.getByText('Tout cocher (1 / 2)');
        changeView({ ...all, features: [] }, false);
        screen.getByText('Aucune adresse à ajouter dans la vue.');
        changeView(firstTwo, false);
        fireEvent.click(screen.getByText('Envoyer 1 adresse à OSM'));
        await screen.findByText('changeset/4500');
        expect(request).toHaveBeenLastCalledWith('osm.addAddresses', {
            municipalityCode: MUNICIPALITY_CODE,
            nodes: [node(2)],
        });
    });

    test('sends nothing until the addresses of the moved map are loaded', async () => {
        mockRequests(null);
        const addresses = missingAddresses(1);
        const changeView = await openList(addresses);
        const isDisabled = () =>
            screen.getByText<HTMLButtonElement>('Envoyer 1 adresse à OSM').disabled;
        expect(isDisabled()).toBe(false);
        changeView(addresses, true);
        expect(isDisabled()).toBe(true);
    });

    test('tells which addresses are left out before sending', async () => {
        mockRequests(null);
        await openList(missingAddresses(0, { ajout_osm: 'porte' }, { code_postal: null }));
        screen.getByText('Aucune adresse à ajouter dans la vue.');
        screen.getByText(/^Laissées de côté: .*entrée.*: 1, sans code postal: 1,/);
        expect(screen.queryByText(/^Envoyer/)).toBeNull();
    });

    test('asks to add by hand the addresses of a unit on several streets', async () => {
        mockRequests(null);
        await openList(missingAddresses(1, { plusieurs_rues: true }, { plusieurs_rues: true }));
        screen.getByText(/^2 adresses non ajoutées: .*plusieurs rues/);
        screen.getByText('Envoyer 1 adresse à OSM');
        expect(screen.queryByText(/^Laissées de côté/)).toBeNull();
    });

    test('asks to add by hand the addresses not on the point of a unit', async () => {
        mockRequests(null);
        await openList(missingAddresses(1, { point_hors_role: true }, { point_hors_role: true }));
        screen.getByText(/^2 adresses non ajoutées: .*pas celui d’une unité du rôle foncier/);
        screen.getByText('Envoyer 1 adresse à OSM');
        expect(screen.queryByText(/^Laissées de côté/)).toBeNull();
    });

    test('tells the addresses refused by the server', async () => {
        mockRequests(null, { ...SAVED, added: 1, not_on_door: ['2 Rue A'] });
        await openList(missingAddresses(2));
        fireEvent.click(screen.getByText('Envoyer 2 adresses à OSM'));
        const refused = await screen.findByText(/^Refusées par le serveur, .*: 2 Rue A$/);
        expect(refused.className).toBe('error');
    });

    test('tells the addresses already in OSM and the failed download', async () => {
        mockRequests(null, {
            changeset_id: null,
            added: 0,
            already_in_osm: ['1 Rue A', '2 Rue A'],
            not_on_door: [],
            is_downloaded: false,
        });
        await openList(missingAddresses(2));
        fireEvent.click(screen.getByText('Envoyer 2 adresses à OSM'));
        await screen.findByText('Rien à envoyer à OSM.');
        screen.getByText('Déjà dans OSM, non ajoutées: 1 Rue A, 2 Rue A');
        screen.getByText(/^Le téléchargement d’OSM a échoué/);
    });

    test('gives the authorization link instead of sending until the edits are authorized', async () => {
        const authorizationUrl = 'https://osm.test/oauth2/authorize?state=a';
        mockRequests(authorizationUrl);
        await openList(missingAddresses(1));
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
        await openList(missingAddresses(1), onSaved, onError);
        fireEvent.click(screen.getByText('Envoyer 1 adresse à OSM'));
        await waitFor(() => expect(onError).toHaveBeenCalledWith(error));
        expect(onSaved).not.toHaveBeenCalled();
        expect(screen.getAllByRole('checkbox')).toHaveLength(2);
    });
});
