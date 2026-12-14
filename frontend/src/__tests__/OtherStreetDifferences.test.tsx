import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import OtherStreetDifferences from '../components/OtherStreetDifferences.js';
import { request } from '../socket.js';

vi.mock('../socket.js', () => ({ request: vi.fn() }));

const IGNORE_BUTTON = 'Ignorer';

/** OSM street of `Chemin du Bord-de-l'Eau` lying on a RQRR segment of another street */
const OSM_DIFFERENCE = {
    source: 'osm' as const,
    id: 610251,
    bounds: [-73.7791, 45.5208, -73.7788, 45.5209] as [number, number, number, number],
    reasons: [
        {
            kind: 'different_name' as const,
            name: "Chemin du Bord-de-l'Eau",
            other_name: 'Rue des Alismas',
            is_official_name: false,
            other_is_official_name: false,
            is_place: false,
            outside_meters: 17,
            street: null,
            other_street: null,
        },
    ],
};

describe('OtherStreetDifferences', () => {
    afterEach(cleanup);

    test('lists the other differences of the street and selects the clicked one', async () => {
        vi.mocked(request).mockResolvedValue([OSM_DIFFERENCE]);
        const onSelect = vi.fn();
        render(
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={onSelect}
                onIgnored={vi.fn()}
                onError={vi.fn()}
            />
        );
        const button = await screen.findByRole('button', { name: 'OSM' });
        expect(request).toHaveBeenCalledWith('rqrr.streetDifferences', {
            source: 'rqrr',
            id: 195601,
        });
        expect(screen.getByRole('listitem').textContent).toContain('« Rue des Alismas »');
        fireEvent.click(button);
        expect(onSelect).toHaveBeenCalledWith({
            source: OSM_DIFFERENCE.source,
            id: OSM_DIFFERENCE.id,
            bounds: OSM_DIFFERENCE.bounds,
        });
    });

    test('ignores the difference whose button is clicked', async () => {
        vi.mocked(request).mockImplementation(async (event: string) =>
            event === 'rqrr.streetDifferences' ? [OSM_DIFFERENCE] : null
        );
        const onIgnored = vi.fn();
        render(
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={vi.fn()}
                onIgnored={onIgnored}
                onError={vi.fn()}
            />
        );
        fireEvent.click(await screen.findByRole('button', { name: IGNORE_BUTTON }));
        await waitFor(() => expect(onIgnored).toHaveBeenCalledTimes(1));
        expect(request).toHaveBeenCalledWith('rqrr.setDifferenceIgnored', {
            source: OSM_DIFFERENCE.source,
            id: OSM_DIFFERENCE.id,
            ignored: true,
        });
    });

    test('keeps the difference ignored here, with a button to cancel', async () => {
        // The street has no other difference once this one is ignored
        let differences = [OSM_DIFFERENCE];
        vi.mocked(request).mockImplementation(async (event: string) =>
            event === 'rqrr.streetDifferences' ? differences : null
        );
        const onIgnored = vi.fn();
        const panel = (ignoredVersion: number) => (
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={ignoredVersion}
                onSelect={vi.fn()}
                onIgnored={onIgnored}
                onError={vi.fn()}
            />
        );
        const { rerender } = render(panel(0));
        fireEvent.click(await screen.findByRole('button', { name: IGNORE_BUTTON }));
        await waitFor(() => expect(onIgnored).toHaveBeenCalledTimes(1));
        differences = [];
        rerender(panel(1));

        const cancel = await screen.findByRole('button', { name: 'Annuler' });
        expect(screen.queryByRole('button', { name: IGNORE_BUTTON })).toBeNull();
        const ignoredText = screen.getByRole('listitem').textContent;
        expect(ignoredText).toContain('« Rue des Alismas »');
        expect(ignoredText).toContain('ignorée');
        fireEvent.click(cancel);

        await waitFor(() => expect(onIgnored).toHaveBeenCalledTimes(2));
        expect(request).toHaveBeenLastCalledWith('rqrr.setDifferenceIgnored', {
            source: OSM_DIFFERENCE.source,
            id: OSM_DIFFERENCE.id,
            ignored: false,
        });
        expect(screen.queryByRole('button', { name: 'Annuler' })).toBeNull();
    });

    test('ignores all the differences that can be at once', async () => {
        const [reason] = OSM_DIFFERENCE.reasons;
        const second = { ...OSM_DIFFERENCE, id: 610252 };
        // To correct in OSM: not ignored with the others
        const missingDiscriminator = {
            ...OSM_DIFFERENCE,
            id: 610253,
            reasons: [
                {
                    ...reason,
                    kind: 'osm_missing_discriminator' as const,
                    name: 'Rue Principale',
                    other_name: 'Rue Principale (Nord)',
                },
            ],
        };
        vi.mocked(request).mockImplementation(async (event: string) =>
            event === 'rqrr.streetDifferences'
                ? [OSM_DIFFERENCE, missingDiscriminator, second]
                : null
        );
        const onIgnored = vi.fn();
        render(
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={vi.fn()}
                onIgnored={onIgnored}
                onError={vi.fn()}
            />
        );
        fireEvent.click(await screen.findByRole('button', { name: 'Ignorer ces 2 différences' }));

        await waitFor(() => expect(onIgnored).toHaveBeenCalledTimes(1));
        const ignoredIds = vi
            .mocked(request)
            .mock.calls.filter(([event]) => event === 'rqrr.setDifferenceIgnored')
            .map(([, change]) => change);
        expect(ignoredIds).toEqual([
            { source: 'osm', id: OSM_DIFFERENCE.id, ignored: true },
            { source: 'osm', id: second.id, ignored: true },
        ]);
    });

    test('does not offer to ignore an OSM name missing the RQRR discriminator', async () => {
        const [reason] = OSM_DIFFERENCE.reasons;
        vi.mocked(request).mockResolvedValue([
            {
                ...OSM_DIFFERENCE,
                reasons: [
                    {
                        ...reason,
                        kind: 'osm_missing_discriminator' as const,
                        name: 'Rue Principale',
                        other_name: 'Rue Principale (Nord)',
                    },
                ],
            },
        ]);
        render(
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={vi.fn()}
                onIgnored={vi.fn()}
                onError={vi.fn()}
            />
        );
        await screen.findByRole('button', { name: 'OSM' });
        expect(screen.queryByRole('button', { name: IGNORE_BUTTON })).toBeNull();
    });

    test('shows nothing when no other one differs', async () => {
        vi.mocked(request).mockResolvedValue([]);
        const { container } = render(
            <OtherStreetDifferences
                source="osm"
                id={1}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={vi.fn()}
                onIgnored={vi.fn()}
                onError={vi.fn()}
            />
        );
        await waitFor(() => expect(request).toHaveBeenCalled());
        expect(container.innerHTML).toEqual('');
    });
    test('attaches the road segments with a wrong RQRR discriminator to the OSM street', async () => {
        const parsed = (original: string, normalized: string, discriminator: string) => ({
            original,
            normalized,
            generic: null,
            determinant: null,
            specific: null,
            number: null,
            number_suffix: null,
            orientation: null,
            discriminator,
        });
        const difference = {
            source: 'rqrr' as const,
            id: 505090,
            bounds: OSM_DIFFERENCE.bounds,
            reasons: [
                {
                    ...OSM_DIFFERENCE.reasons[0],
                    municipality_code: 65005,
                    name: '59e Avenue (Fabreville)',
                    other_name: '59e Avenue (Laval-Ouest)',
                    other_is_official_name: true,
                    street: parsed(
                        '59e Avenue (Fabreville)',
                        '59e avenue (fabreville)',
                        'Fabreville'
                    ),
                    other_street: parsed(
                        '59e Avenue (Laval-Ouest)',
                        '59e avenue (laval-ouest)',
                        'Laval-Ouest'
                    ),
                },
            ],
        };
        vi.mocked(request).mockResolvedValue([difference]);
        const onIgnored = vi.fn();
        render(
            <OtherStreetDifferences
                source="rqrr"
                id={195601}
                osmStreetsVersion={0}
                ignoredVersion={0}
                onSelect={vi.fn()}
                onIgnored={onIgnored}
                onError={vi.fn()}
            />
        );
        fireEvent.click(
            await screen.findByRole('button', {
                name: 'Discriminant RQRR erroné: rattacher à « 59e Avenue (Laval-Ouest) »',
            })
        );
        await waitFor(() => expect(onIgnored).toHaveBeenCalledTimes(1));
        expect(request).toHaveBeenCalledWith('streetValidation.action', {
            municipalityCode: 65005,
            normalized: '59e avenue (fabreville)',
            action: 'attach',
            target: '59e avenue (laval-ouest)',
        });
    });
});
