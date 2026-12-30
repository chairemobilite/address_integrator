import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import StreetCandidates from '../components/StreetCandidates.js';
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
vi.mock('@awesome.me/webawesome/dist/react/input/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { label: string; value: string; onInput: React.FormEventHandler };
    return {
        default: ({ label, value, onInput }: Props) =>
            createElement('input', { 'aria-label': label, value, onChange: onInput }),
    };
});
vi.mock('../socket.js', () => ({ request: vi.fn() }));

const MUNICIPALITY_CODE = 1023;
const STREET = 'chemin genevieve';
const SEARCH_EVENT = 'streetValidation.search';
const SEARCH_LABEL = 'Chercher une autre rue';
const NO_RESULT = 'Aucune autre rue trouvée';
const FOUND = { normalized: 'rue des pins', name: 'Rue des Pins', sources: ['RQRR', 'OSM'] };
const OTHER_FOUND = { normalized: 'rue du quai', name: 'Rue du Quai', sources: ['PR'] };

/** Server answers: `search` for the searched name, and no proposed street */
const answer = (search: (query: string) => Promise<object[]>) =>
    vi
        .mocked(request)
        .mockImplementation((event: string, payload?: unknown) =>
            event === SEARCH_EVENT
                ? search((payload as { query: string }).query)
                : Promise.resolve({ candidates: [] })
        );

const renderCandidates = (normalized: string, onLink = vi.fn(() => Promise.resolve())) => (
    <StreetCandidates
        municipalityCode={MUNICIPALITY_CODE}
        normalized={normalized}
        onLink={onLink}
        onError={vi.fn()}
    />
);

const searchInput = () => screen.getByLabelText<HTMLInputElement>(SEARCH_LABEL);
const type = (query: string) => fireEvent.change(searchInput(), { target: { value: query } });
const searchCalls = () => vi.mocked(request).mock.calls.filter(([event]) => event === SEARCH_EVENT);

describe('StreetCandidates', () => {
    afterEach(() => {
        cleanup();
        vi.useRealTimers();
        vi.clearAllMocks();
    });

    test.each([
        { description: 'replaces with', button: 'Remplacer par', link: 'replace' },
        { description: 'adds as alternate of', button: 'Nom alternatif', link: 'addAlternate' },
    ])(
        '$description a street found by its name, without proposed street',
        async ({ button, link }) => {
            answer(async () => [{ ...FOUND, normalized: STREET, name: 'Itself' }, FOUND]);
            const onLink = vi.fn(() => Promise.resolve());
            render(renderCandidates(STREET, onLink));

            type('pins');

            expect(await screen.findByText(FOUND.name)).toBeDefined();
            expect(screen.getByText(FOUND.sources.join(' '))).toBeDefined();
            // The street is not proposed to itself: a single button of each kind
            expect(screen.queryByText('Itself')).toBeNull();
            fireEvent.click(screen.getByRole('button', { name: button }));

            await waitFor(() =>
                expect(onLink.mock.calls).toEqual([[link, FOUND.normalized, undefined]])
            );
            expect(searchCalls()).toEqual([
                [SEARCH_EVENT, { municipalityCode: MUNICIPALITY_CODE, query: 'pins' }],
            ]);
        }
    );

    test.each([
        { description: 'no street found', found: [] },
        { description: 'only the street itself found', found: [{ ...FOUND, normalized: STREET }] },
    ])('says that there is no other street: $description', async ({ found }) => {
        answer(async () => found);
        render(renderCandidates(STREET));
        expect(screen.queryByText(NO_RESULT)).toBeNull();

        type('genevieve');
        expect(await screen.findByText(NO_RESULT)).toBeDefined();

        type('');
        expect(screen.queryByText(NO_RESULT)).toBeNull();
    });

    test('searches nothing for a blank name', () => {
        vi.useFakeTimers();
        answer(async () => [FOUND]);
        render(renderCandidates(STREET));

        type('  ');
        vi.runAllTimers();

        expect(searchCalls()).toEqual([]);
    });

    test('ignores the answer of an older search', async () => {
        const resolvers = new Map<string, (found: object[]) => void>();
        answer((query) => new Promise((resolve) => resolvers.set(query, resolve)));
        render(renderCandidates(STREET));

        type('pins');
        await waitFor(() => expect(resolvers.has('pins')).toBe(true));
        type('quai');
        await waitFor(() => expect(resolvers.has('quai')).toBe(true));
        resolvers.get('quai')?.([OTHER_FOUND]);
        await screen.findByText(OTHER_FOUND.name);
        await act(async () => resolvers.get('pins')?.([FOUND]));

        expect(screen.queryByText(FOUND.name)).toBeNull();
        expect(screen.getByText(OTHER_FOUND.name)).toBeDefined();
    });

    test('clears the search once another street is selected', async () => {
        answer(async () => [FOUND]);
        const { rerender } = render(renderCandidates(STREET));
        type('pins');
        await screen.findByText(FOUND.name);

        rerender(renderCandidates('chemin du quai'));

        expect(searchInput().value).toEqual('');
        expect(screen.queryByText(FOUND.name)).toBeNull();
    });

    test('shows the error of the server', async () => {
        answer(() => Promise.reject(new Error('no server')));
        render(renderCandidates(STREET));

        type('pins');

        expect(await screen.findByText('no server')).toBeDefined();
        expect(screen.queryByText(NO_RESULT)).toBeNull();
    });
});
