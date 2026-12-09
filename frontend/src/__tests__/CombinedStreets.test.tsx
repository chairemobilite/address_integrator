import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import CombinedStreets from '../components/CombinedStreets.js';
import type { ReplacedOsm } from '../components/OsmDownloadControl.js';
import { request } from '../socket.js';

vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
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

const renderPanel = (osmDownloaded: ReplacedOsm[] | undefined, onCombinedChange = vi.fn()) => (
    <CombinedStreets
        municipalityCode={MUNICIPALITY_CODE}
        municipalityName="Laval"
        onSelect={vi.fn()}
        onSelectDifference={vi.fn()}
        onLocate={vi.fn()}
        onSectionsChange={vi.fn()}
        ignoredVersion={0}
        osmDownloaded={osmDownloaded}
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
});
