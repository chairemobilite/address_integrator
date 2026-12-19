import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import OsmNameFix from '../components/OsmNameFix.js';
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

const STREET_ID = 7;
const LIST_BUTTON = 'Corriger le nom dans OSM…';
const SPELLING_FIX = {
    id: STREET_ID,
    way_id: 70,
    name: 'Rue du Pont Viau',
    official_name: null,
    official_name_left: null,
    official_name_right: null,
    fixed_name: 'Rue du Pont-Viau',
    fixed_official_name: null,
    fixed_official_name_left: null,
    fixed_official_name_right: null,
    is_to_split: false,
    is_spelling_only: true,
};
const DISCRIMINATOR_FIX = {
    id: 8,
    way_id: 80,
    name: 'Rue A',
    official_name: null,
    official_name_left: null,
    official_name_right: null,
    fixed_name: null,
    fixed_official_name: 'Rue A (Nord)',
    fixed_official_name_left: null,
    fixed_official_name_right: null,
    is_to_split: false,
    is_spelling_only: true,
};
const OTHER_NAME_FIX = {
    id: 9,
    way_id: 90,
    name: 'Boulevard Pie-IX',
    official_name: null,
    official_name_left: null,
    official_name_right: null,
    fixed_name: null,
    fixed_official_name: 'Route 125',
    fixed_official_name_left: null,
    fixed_official_name_right: null,
    is_to_split: false,
    is_spelling_only: false,
};
const FIXES = [SPELLING_FIX, DISCRIMINATOR_FIX, OTHER_NAME_FIX];
/** Paths with the name of the street along it */
const SIDEWALK_FIX = {
    way_id: 71,
    highway: 'footway',
    name: 'Rue du Pont Viau',
    fixed_name: 'Rue du Pont-Viau',
};
const CYCLEWAY_FIX = { ...SIDEWALK_FIX, way_id: 72, highway: 'cycleway' };
const CHANGESET_ID = 4500;

/** Answer the list of corrections with `listed`, and the save with the changeset id */
const mockRequests = (listed: unknown, changesetId: number | null = CHANGESET_ID) =>
    vi
        .mocked(request)
        .mockImplementation((event: string) =>
            Promise.resolve(event === 'osm.nameFixes' ? listed : changesetId)
        );

describe('OsmNameFix', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockReset();
    });

    test('lists the corrections, checked when they only correct the spelling', async () => {
        mockRequests({ fixes: FIXES, path_fixes: [], authorization_url: null });
        render(<OsmNameFix id={STREET_ID} onFixed={vi.fn()} onError={vi.fn()} />);
        expect(request).not.toHaveBeenCalled();
        fireEvent.click(screen.getByText(LIST_BUTTON));
        const checkboxes = await screen.findAllByRole<HTMLInputElement>('checkbox');
        expect(request).toHaveBeenCalledWith('osm.nameFixes', STREET_ID);
        expect(checkboxes.map((checkbox) => checkbox.checked)).toEqual([true, true, false]);
        expect(checkboxes.map((checkbox) => checkbox.parentElement?.textContent)).toEqual([
            ' way/70: name « Rue du Pont Viau » → « Rue du Pont-Viau »',
            ' way/80: official_name «  » → « Rue A (Nord) »',
            ' way/90: official_name «  » → « Route 125 » autre nom: name est gardé et le nom RQRR va dans official_name. Corriger name à la main dans OSM si c’est une erreur',
        ]);
    });

    test('lists the tags of a way to split, without checkbox', async () => {
        const fix = {
            ...DISCRIMINATOR_FIX,
            fixed_official_name: 'Rue A (Nord);Rue A (Sud)',
            fixed_official_name_left: 'Rue A (Nord)',
            fixed_official_name_right: 'Rue A (Sud)',
            is_to_split: true,
        };
        mockRequests({ fixes: [fix], path_fixes: [], authorization_url: null });
        const { container } = render(
            <OsmNameFix id={STREET_ID} onFixed={vi.fn()} onError={vi.fn()} />
        );
        fireEvent.click(screen.getByText(LIST_BUTTON));
        await screen.findByText(/way\/80/);
        expect(screen.queryAllByRole('checkbox')).toEqual([]);
        const tags = [...container.querySelectorAll('code')].map((tag) => tag.textContent);
        expect(tags).toEqual([
            'official_name=Rue A (Nord);Rue A (Sud)',
            'official_name:left=Rue A (Nord)',
            'official_name:right=Rue A (Sud)',
        ]);
    });

    test('saves the checked corrections in one request', async () => {
        mockRequests({ fixes: FIXES, path_fixes: [], authorization_url: null });
        const onFixed = vi.fn();
        render(<OsmNameFix id={STREET_ID} onFixed={onFixed} onError={vi.fn()} />);
        fireEvent.click(screen.getByText(LIST_BUTTON));
        const checkboxes = await screen.findAllByRole('checkbox');
        // The first one is unchecked, the last one checked
        fireEvent.click(checkboxes[0]);
        fireEvent.click(checkboxes[2]);
        fireEvent.click(screen.getByText('Envoyer 2 corrections à OSM'));
        await screen.findByText(/changeset 4500/);
        expect(request).toHaveBeenLastCalledWith('osm.saveNameFixes', {
            id: STREET_ID,
            streetIds: [DISCRIMINATOR_FIX.id, OTHER_NAME_FIX.id],
            pathWayIds: [],
        });
        expect(onFixed).toHaveBeenCalledTimes(1);
        expect(screen.queryAllByRole('checkbox')).toEqual([]);
    });

    test('tells that the corrections were already in OSM when no changeset was needed', async () => {
        mockRequests({ fixes: FIXES, path_fixes: [], authorization_url: null }, null);
        const onFixed = vi.fn();
        render(<OsmNameFix id={STREET_ID} onFixed={onFixed} onError={vi.fn()} />);
        fireEvent.click(screen.getByText(LIST_BUTTON));
        await screen.findAllByRole('checkbox');
        fireEvent.click(screen.getByText('Envoyer 2 corrections à OSM'));
        await screen.findByText(/Déjà corrigé dans OSM: rien à envoyer\./);
        expect(onFixed).toHaveBeenCalledTimes(1);
    });

    test.each([
        {
            description: 'checked with streets only spelled differently',
            fixes: [SPELLING_FIX],
            expectedChecked: [true, true, true],
            expectedPathWayIds: [SIDEWALK_FIX.way_id, CYCLEWAY_FIX.way_id],
            saveButton: 'Envoyer 3 corrections à OSM',
        },
        {
            description: 'to check by the user with a street of another name',
            fixes: [OTHER_NAME_FIX],
            expectedChecked: [false, false, false],
            expectedPathWayIds: [SIDEWALK_FIX.way_id],
            saveButton: 'Envoyer 1 correction à OSM',
        },
    ])(
        'paths along the streets: $description',
        async ({ fixes, expectedChecked, expectedPathWayIds, saveButton }) => {
            mockRequests({
                fixes,
                path_fixes: [SIDEWALK_FIX, CYCLEWAY_FIX],
                authorization_url: null,
            });
            render(<OsmNameFix id={STREET_ID} onFixed={vi.fn()} onError={vi.fn()} />);
            fireEvent.click(screen.getByText(LIST_BUTTON));
            const checkboxes = await screen.findAllByRole<HTMLInputElement>('checkbox');
            expect(checkboxes.map((checkbox) => checkbox.checked)).toEqual(expectedChecked);
            expect(checkboxes[1].parentElement?.textContent).toBe(
                ' way/71 (footway): name « Rue du Pont Viau » → « Rue du Pont-Viau »'
            );
            // The sidewalk is checked when it is not, and the street of another name stays unchecked
            if (!checkboxes[1].checked) {
                fireEvent.click(checkboxes[1]);
            }
            fireEvent.click(screen.getByText(saveButton));
            await screen.findByText(/changeset 4500/);
            expect(request).toHaveBeenLastCalledWith('osm.saveNameFixes', {
                id: STREET_ID,
                streetIds: fixes.filter((fix) => fix.is_spelling_only).map((fix) => fix.id),
                pathWayIds: expectedPathWayIds,
            });
        }
    );

    test('nothing can be saved without a checked correction', async () => {
        mockRequests({ fixes: [OTHER_NAME_FIX], path_fixes: [], authorization_url: null });
        render(<OsmNameFix id={STREET_ID} onFixed={vi.fn()} onError={vi.fn()} />);
        fireEvent.click(screen.getByText(LIST_BUTTON));
        const save = await screen.findByText<HTMLButtonElement>('Envoyer 0 correction à OSM');
        expect(save.disabled).toBe(true);
    });

    test('gives the authorization link instead of saving until the edits are authorized', async () => {
        const authorizationUrl = 'https://osm.test/oauth2/authorize?state=a';
        mockRequests({ fixes: FIXES, path_fixes: [], authorization_url: authorizationUrl });
        render(<OsmNameFix id={STREET_ID} onFixed={vi.fn()} onError={vi.fn()} />);
        fireEvent.click(screen.getByText(LIST_BUTTON));
        const link = await screen.findByText<HTMLAnchorElement>(
            'Autoriser les modifications dans OSM'
        );
        expect(link.href).toBe(authorizationUrl);
        expect(screen.queryByText(/Envoyer/)).toBeNull();
    });

    test('reports the error of a refused save and keeps the list', async () => {
        vi.mocked(request).mockImplementation((event: string) =>
            event === 'osm.nameFixes'
                ? Promise.resolve({
                      fixes: [SPELLING_FIX],
                      path_fixes: [],
                      authorization_url: null,
                  })
                : Promise.reject(new Error('OSM API: failed to upload the ways (409 Conflict)'))
        );
        const [onFixed, onError] = [vi.fn(), vi.fn()];
        render(<OsmNameFix id={STREET_ID} onFixed={onFixed} onError={onError} />);
        fireEvent.click(screen.getByText(LIST_BUTTON));
        fireEvent.click(await screen.findByText('Envoyer 1 correction à OSM'));
        await waitFor(() =>
            expect(onError).toHaveBeenCalledWith(
                'OSM API: failed to upload the ways (409 Conflict)'
            )
        );
        expect(onFixed).not.toHaveBeenCalled();
        expect(screen.getAllByRole('checkbox')).toHaveLength(1);
    });
});
