import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import StreetDifferenceActions from '../components/StreetDifferenceActions.js';
import { request } from '../socket.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): plain elements instead
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { onClick?: () => void; children?: React.ReactNode };
    return {
        default: ({ onClick, children }: Props) => createElement('button', { onClick }, children),
    };
});
vi.mock('@awesome.me/webawesome/dist/react/textarea/index.js', async () => {
    const { createElement } = await import('react');
    type Props = Pick<React.ComponentProps<'textarea'>, 'value' | 'onInput' | 'onKeyDown' | 'ref'>;
    return {
        default: ({ value, onInput, onKeyDown, ref }: Props) =>
            createElement('textarea', { value, onInput, onKeyDown, ref, readOnly: true }),
    };
});
// Neither ignored nor reported
vi.mock('../socket.js', () => ({ request: vi.fn(() => Promise.resolve(null)) }));

const IGNORE_BUTTON = 'Ignorer la différence (I)';

const RQRR_REPORTS = [
    'removed',
    'geometry',
    'rqrr_missing_discriminator',
    'qo_discriminator',
    'odonym',
    'other_street',
    'postponed',
];

describe('StreetDifferenceActions choices', () => {
    afterEach(cleanup);

    test.each([
        {
            description: 'RQRR segment without difference: the reports are offered',
            source: 'rqrr' as const,
            hasDifference: false,
            missesDiscriminator: false,
            expectedChoices: ['', ...RQRR_REPORTS],
        },
        {
            description: 'OSM street without difference: nothing is offered',
            source: 'osm' as const,
            hasDifference: false,
            missesDiscriminator: false,
            expectedChoices: [],
        },
        {
            description: 'RQRR segment with a difference: it can be ignored or reported',
            source: 'rqrr' as const,
            hasDifference: true,
            missesDiscriminator: false,
            canIgnore: true,
            expectedChoices: ['', ...RQRR_REPORTS],
        },
        {
            description: 'OSM street with a difference: it can be ignored',
            source: 'osm' as const,
            hasDifference: true,
            missesDiscriminator: false,
            canIgnore: true,
            expectedChoices: ['', 'missing', 'osm_fix', 'postponed'],
        },
        {
            description: 'OSM street missing the RQRR discriminator: it cannot be ignored',
            source: 'osm' as const,
            hasDifference: true,
            missesDiscriminator: true,
            expectedChoices: ['', 'missing', 'osm_fix', 'postponed'],
        },
    ])(
        '$description',
        async ({ source, hasDifference, missesDiscriminator, canIgnore, expectedChoices }) => {
            const { container } = render(
                <StreetDifferenceActions
                    source={source}
                    id={1}
                    groupIds={[]}
                    isGrouped={false}
                    hasDifference={hasDifference}
                    missesDiscriminator={missesDiscriminator}
                    onChange={vi.fn()}
                    onError={vi.fn()}
                />
            );
            // Rendered once the saved decisions are loaded
            await waitFor(() =>
                expect(container.querySelector('.street-difference-actions')).not.toBeNull()
            );
            const choices = screen
                .queryAllByRole('option')
                .map((option) => (option as HTMLOptionElement).value);
            expect(choices).toEqual(expectedChoices);
            expect(screen.queryByRole('button', { name: IGNORE_BUTTON }) !== null).toBe(
                canIgnore ?? false
            );
        }
    );
});

describe('StreetDifferenceActions decisions', () => {
    afterEach(() => {
        cleanup();
        vi.mocked(request).mockClear();
    });

    /** Menu of a RQRR road segment differing from OSM, once its saved decisions are loaded */
    const renderMenu = async (onChange = vi.fn()) => {
        const { container } = render(
            <StreetDifferenceActions
                source="rqrr"
                id={7}
                groupIds={[]}
                isGrouped={false}
                hasDifference
                missesDiscriminator={false}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
        await waitFor(() =>
            expect(container.querySelector('.street-difference-actions')).not.toBeNull()
        );
        return onChange;
    };
    const IGNORED = ['rqrr.setDifferenceIgnored', { source: 'rqrr', id: 7, ignored: true }];

    test.each([
        {
            description: 'its button',
            ignore: () => fireEvent.click(screen.getByRole('button', { name: IGNORE_BUTTON })),
        },
        { description: 'its key', ignore: () => fireEvent.keyDown(document.body, { key: 'i' }) },
    ])('ignores the difference with $description', async ({ ignore }) => {
        const onChange = await renderMenu();
        ignore();
        await waitFor(() => expect(onChange).toHaveBeenCalledWith('saved'));
        expect(request).toHaveBeenCalledWith(...IGNORED);
        // Ignored once: neither the button nor the key ignores again
        expect(screen.queryByRole('button', { name: IGNORE_BUTTON })).toBeNull();
        fireEvent.keyDown(document.body, { key: 'i' });
        expect(onChange).toHaveBeenCalledTimes(1);
    });

    test.each([
        { description: 'typed in the note', target: () => screen.getByRole('textbox'), key: 'i' },
        { description: 'with Ctrl', target: () => document.body, key: 'i', ctrlKey: true },
        { description: 'another key', target: () => document.body, key: 'o' },
    ])('does not ignore: $description', async ({ target, key, ctrlKey }) => {
        const onChange = await renderMenu();
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'geometry' } });
        fireEvent.keyDown(target(), { key, ctrlKey });
        await Promise.resolve();
        expect(onChange).not.toHaveBeenCalled();
    });

    test('focuses the note of the chosen report, saved by Ctrl+Enter', async () => {
        const onChange = await renderMenu();
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'geometry' } });
        const note = screen.getByRole('textbox');
        await waitFor(() => expect(document.activeElement).toBe(note));
        fireEvent.input(note, { target: { value: ' trop long ' } });
        fireEvent.keyDown(note, { key: 'Enter', ctrlKey: true });

        await waitFor(() => expect(onChange).toHaveBeenCalledWith('saved'));
        expect(request).toHaveBeenCalledWith('rqrr.setReport', {
            source: 'rqrr',
            id: 7,
            report: { kind: 'geometry', note: 'trop long' },
        });
    });

    test('changes the kind and the note of a saved report', async () => {
        vi.mocked(request).mockImplementation(async (event: string) =>
            event === 'rqrr.report' ? { kind: 'geometry', note: 'trop long' } : null
        );
        const onChange = await renderMenu();
        expect(screen.queryByRole('combobox')).toBeNull();

        fireEvent.click(screen.getByRole('button', { name: 'Modifier' }));
        expect((screen.getByRole('textbox') as HTMLTextAreaElement).value).toBe('trop long');
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'removed' } });
        fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }));

        await waitFor(() => expect(onChange).toHaveBeenCalledWith('saved'));
        expect(request).toHaveBeenLastCalledWith('rqrr.setReport', {
            source: 'rqrr',
            id: 7,
            report: { kind: 'removed', note: 'trop long' },
        });
        vi.mocked(request).mockImplementation(() => Promise.resolve(null));
    });
});
