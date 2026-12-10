import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import CombinedStreets, { type FollowedChanges } from '../components/CombinedStreets.js';
import type { ReplacedOsm } from '../components/OsmDownloadControl.js';
import { request } from '../socket.js';

vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { onClick?: () => void; children?: React.ReactNode };
    return {
        default: ({ onClick, children }: Props) => createElement('button', { onClick }, children),
    };
});
vi.mock('../components/QoReportDialog.js', () => ({ default: () => null }));
vi.mock('../components/ResetCombinedStreets.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({
    request: vi.fn(),
    socket: { on: vi.fn(), off: vi.fn() },
}));

const MUNICIPALITY_CODE = 65005;
const REFRESH_EVENT = 'streetValidation.refresh';
const NONE_ADDED = '0 rue ajoutée (RQRR, PR et OSM)';
const TWO_ADDED = '2 rues ajoutées (RQRR, PR et OSM)';
const SUMMARY = {
    municipality_code: MUNICIPALITY_CODE,
    perfect_matches_to_save: 0,
    osm_mismatched: [],
    to_check: [],
    queue: [],
};

/** Server answers: the saved or refreshed summary, lists for the other events */
const answer = (refreshed: object | null) =>
    vi.mocked(request).mockImplementation(async (event: string) => {
        if (event === 'streetValidation.summary') {
            return { ...SUMMARY, saved_perfect_matches: 0 };
        }
        return event === REFRESH_EVENT ? refreshed : [];
    });

/** As kept by the parent of the panel, emptied after each test */
const followedChanges = new Map<number, FollowedChanges>();

const renderPanel = (
    osmDownloaded: ReplacedOsm[] | undefined,
    onCombinedChange = vi.fn(),
    decisionVersion = 0
) => (
    <CombinedStreets
        municipalityCode={MUNICIPALITY_CODE}
        municipalityName="Laval"
        onSelect={vi.fn()}
        onSelectDifference={vi.fn()}
        onLocate={vi.fn()}
        onSectionsChange={vi.fn()}
        ignoredVersion={0}
        osmDownloaded={osmDownloaded}
        decisionVersion={decisionVersion}
        followedChanges={followedChanges}
        onCombinedChange={onCombinedChange}
        deselectVersion={0}
        detailsElement={null}
        onError={vi.fn()}
    />
);

const refreshCalls = () =>
    vi.mocked(request).mock.calls.filter(([event]) => event === REFRESH_EVENT);

describe('CombinedStreets after an OSM download', () => {
    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
        followedChanges.clear();
    });

    test('combines the streets of the municipality whose OSM streets were downloaded', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const onCombinedChange = vi.fn();
        const { rerender } = render(renderPanel(undefined, onCombinedChange));
        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([]);

        rerender(
            renderPanel(
                [{ municipalityCode: MUNICIPALITY_CODE, streets: 12, addresses: 3 }],
                onCombinedChange
            )
        );

        await screen.findByText(TWO_ADDED);
        expect(onCombinedChange).toHaveBeenCalledTimes(1);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test.each([
        {
            description: 'addresses downloaded without the streets',
            osmDownloaded: [{ municipalityCode: MUNICIPALITY_CODE, addresses: 3 }],
        },
        {
            description: 'streets of another municipality downloaded',
            osmDownloaded: [{ municipalityCode: 66023, streets: 12, addresses: 3 }],
        },
    ])('does not combine again: $description', async ({ osmDownloaded }) => {
        answer(null);
        const { rerender } = render(renderPanel(undefined));
        await screen.findByText(NONE_ADDED);

        rerender(renderPanel(osmDownloaded));

        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([]);
    });

    test('keeps the lists of a municipality never validated', async () => {
        answer(null);
        const onCombinedChange = vi.fn();
        render(
            renderPanel(
                [{ municipalityCode: MUNICIPALITY_CODE, streets: 12, addresses: 3 }],
                onCombinedChange
            )
        );

        await waitFor(() => expect(refreshCalls()).toHaveLength(1));
        await screen.findByText(NONE_ADDED);
        expect(onCombinedChange).not.toHaveBeenCalled();
    });

    test('combines the streets after a difference is ignored or reported', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const onCombinedChange = vi.fn();
        const { rerender } = render(renderPanel(undefined, onCombinedChange));
        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([]);

        rerender(renderPanel(undefined, onCombinedChange, 1));

        await screen.findByText(TWO_ADDED);
        expect(onCombinedChange).toHaveBeenCalledTimes(1);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test('combines once for a download and a decision made while the panel was removed', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const downloaded = [{ municipalityCode: MUNICIPALITY_CODE, streets: 12, addresses: 3 }];
        const first = render(renderPanel(undefined));
        await screen.findByText(NONE_ADDED);
        first.unmount();

        const second = render(renderPanel(downloaded, vi.fn(), 1));
        await screen.findByText(TWO_ADDED);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
        second.unmount();

        render(renderPanel(downloaded, vi.fn(), 1));
        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test('does not combine for the decisions made before the municipality was selected', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        render(renderPanel(undefined, vi.fn(), 3));

        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([]);
    });

    test('combines once more for the decisions made while it was combining', async () => {
        // Each refresh waits for the test to end it
        const endRefresh: (() => void)[] = [];
        vi.mocked(request).mockImplementation((event: string) => {
            if (event === REFRESH_EVENT) {
                return new Promise((resolve) =>
                    endRefresh.push(() => resolve({ ...SUMMARY, saved_perfect_matches: 2 }))
                );
            }
            return Promise.resolve(
                event === 'streetValidation.summary' ? { ...SUMMARY, saved_perfect_matches: 0 } : []
            );
        });
        const { rerender } = render(renderPanel(undefined));
        await screen.findByText(NONE_ADDED);

        for (const decisionVersion of [1, 2, 3]) {
            rerender(renderPanel(undefined, vi.fn(), decisionVersion));
        }
        await waitFor(() => expect(refreshCalls()).toHaveLength(1));
        endRefresh[0]();
        await waitFor(() => expect(refreshCalls()).toHaveLength(2));
        endRefresh[1]();

        await screen.findByText(TWO_ADDED);
        expect(refreshCalls()).toHaveLength(2);
    });

    test('keeps the progress of the validation when a combination ends meanwhile', async () => {
        const COMBINING = 'Enregistrement des rues qui peuvent maintenant être combinées…';
        // The validation never ends, the combination waits for the test to end it
        let endRefresh = () => {};
        vi.mocked(request).mockImplementation((event: string) => {
            if (event === 'streetValidation.start') {
                return new Promise(() => {});
            }
            if (event === REFRESH_EVENT) {
                return new Promise((resolve) => {
                    endRefresh = () => resolve({ ...SUMMARY, saved_perfect_matches: 2 });
                });
            }
            return Promise.resolve(
                event === 'streetValidation.summary' ? { ...SUMMARY, saved_perfect_matches: 0 } : []
            );
        });
        const { rerender } = render(renderPanel(undefined));
        await screen.findByText(NONE_ADDED);

        fireEvent.click(screen.getByText('Revalider les rues'));
        await screen.findByText('Démarrage…');
        rerender(renderPanel(undefined, vi.fn(), 1));
        await waitFor(() => expect(refreshCalls()).toHaveLength(1));
        endRefresh();

        await screen.findByText(TWO_ADDED);
        expect(screen.queryByText('Démarrage…')).not.toBeNull();
        expect(screen.queryByText(COMBINING)).toBeNull();
    });
});
