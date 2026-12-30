import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen, within } from '@testing-library/dom';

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
vi.mock('@awesome.me/webawesome/dist/react/dialog/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { label: string; open: boolean; children?: React.ReactNode };
    return {
        default: ({ label, open, children }: Props) =>
            open && createElement('div', { role: 'dialog', 'aria-label': label }, children),
    };
});
// jsdom does not provide ElementInternals (Web Awesome form controls): a plain element instead
vi.mock('@awesome.me/webawesome/dist/react/input/index.js', async () => {
    const { createElement } = await import('react');
    type Props = Pick<React.ComponentProps<'input'>, 'value' | 'onInput'> & { label: string };
    return {
        default: ({ label, value, onInput }: Props) =>
            createElement('input', { 'aria-label': label, value, onChange: onInput }),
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
    // The whole validation ran: it is not started again for a municipality with nothing left
    fully_validated: true,
};
const START_EVENT = 'streetValidation.start';

/** Street missing from the property registry, to confirm */
const TO_CONFIRM = {
    name: 'Chemin Absent',
    rqrr_name: 'Chemin Absent',
    normalized: 'chemin absent',
    sources: ['RQRR', 'OSM'],
};

/** Server answers: the saved or refreshed summary, lists for the other events */
const answer = (refreshed: object | null) =>
    vi.mocked(request).mockImplementation(async (event: string) => {
        if (event === 'streetValidation.summary') {
            return { ...SUMMARY, saved_perfect_matches: 0 };
        }
        return event === REFRESH_EVENT ? refreshed : [];
    });

/** Keys of the differing streets of the municipality, and once the last difference of one is decided */
const TWO_DIFFERING = ['rue a', 'rue b'];
const ONE_DIFFERING = ['rue b'];

/** As kept by the parent of the panel, emptied after each test */
const followedChanges = new Map<number, FollowedChanges>();

const renderPanel = (
    osmDownloaded: ReplacedOsm[] | undefined,
    onCombinedChange = vi.fn(),
    // `null` while they load
    differingKeys: string[] | null = TWO_DIFFERING,
    // Street selected on the map and element of the left panel for its details
    selected: { key?: string; detailsElement: HTMLElement | null } = { detailsElement: null }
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
        differingKeys={differingKeys ?? undefined}
        followedChanges={followedChanges}
        onCombinedChange={onCombinedChange}
        deselectVersion={0}
        selectedKey={selected.key}
        detailsElement={selected.detailsElement}
        onError={vi.fn()}
    />
);

const refreshCalls = () =>
    vi.mocked(request).mock.calls.filter(([event]) => event === REFRESH_EVENT);

describe('CombinedStreets after an OSM download', () => {
    // The differing streets were already compared and followed by a combination, as after the page is loaded
    beforeEach(() => {
        followedChanges.set(MUNICIPALITY_CODE, {
            osmDownloaded: undefined,
            differingKeys: undefined,
            compared: true,
        });
    });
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
        // The map waits for the combination, even without result
        expect(onCombinedChange).toHaveBeenCalledTimes(1);
    });

    test('combines the streets once a street has no difference left', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const onCombinedChange = vi.fn();
        const { rerender } = render(renderPanel(undefined, onCombinedChange));
        await screen.findByText(NONE_ADDED);
        // Compared again after a decision leaving other differences to its street, or while loading
        rerender(renderPanel(undefined, onCombinedChange, [...TWO_DIFFERING]));
        rerender(renderPanel(undefined, onCombinedChange, null));
        expect(refreshCalls()).toEqual([]);

        rerender(renderPanel(undefined, onCombinedChange, ONE_DIFFERING));

        await screen.findByText(TWO_ADDED);
        expect(onCombinedChange).toHaveBeenCalledTimes(1);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test('combines once for a download, whatever the streets differing after it', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const downloaded = [{ municipalityCode: MUNICIPALITY_CODE, streets: 12, addresses: 3 }];
        const first = render(renderPanel(undefined));
        await screen.findByText(NONE_ADDED);
        first.unmount();

        const second = render(renderPanel(downloaded, vi.fn(), TWO_DIFFERING));
        await screen.findByText(TWO_ADDED);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
        second.unmount();

        // The streets compared after the download are those the combination had
        render(renderPanel(downloaded, vi.fn(), ONE_DIFFERING));
        await screen.findByText(NONE_ADDED);
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test('combines once at the first comparison of the streets of the municipality', async () => {
        followedChanges.clear();
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const { rerender } = render(renderPanel(undefined, vi.fn(), null));
        expect(refreshCalls()).toEqual([]);
        rerender(renderPanel(undefined, vi.fn(), ONE_DIFFERING));

        await screen.findByText(TWO_ADDED);
        rerender(renderPanel(undefined, vi.fn(), [...ONE_DIFFERING]));
        expect(refreshCalls()).toEqual([[REFRESH_EVENT, MUNICIPALITY_CODE]]);
    });

    test('combines at the next comparison after a combination that failed', async () => {
        answer({ ...SUMMARY, saved_perfect_matches: 2 });
        const onFailedChange = vi.fn();
        const { rerender } = render(renderPanel(undefined, onFailedChange));
        await screen.findByText(NONE_ADDED);
        vi.mocked(request).mockRejectedValueOnce(new Error('no server'));
        rerender(renderPanel(undefined, onFailedChange, ONE_DIFFERING));
        await waitFor(() => expect(refreshCalls()).toHaveLength(1));
        expect(screen.queryByText(TWO_ADDED)).toBeNull();
        // The map waits for the combination, even failed
        await waitFor(() => expect(onFailedChange).toHaveBeenCalledTimes(1));

        // Same differing streets as when the combination failed
        rerender(renderPanel(undefined, vi.fn(), [...ONE_DIFFERING]));

        await screen.findByText(TWO_ADDED);
        expect(refreshCalls()).toHaveLength(2);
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

        for (const differingKeys of [ONE_DIFFERING, [], TWO_DIFFERING]) {
            rerender(renderPanel(undefined, vi.fn(), differingKeys));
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
        rerender(renderPanel(undefined, vi.fn(), ONE_DIFFERING));
        await waitFor(() => expect(refreshCalls()).toHaveLength(1));
        endRefresh();

        await screen.findByText(TWO_ADDED);
        expect(screen.queryByText('Démarrage…')).not.toBeNull();
        expect(screen.queryByText(COMBINING)).toBeNull();
    });

    test('confirms a reported street missing from a required source', async () => {
        const reported = {
            name: 'Chemin Signalé',
            rqrr_name: 'Chemin Signalé',
            normalized: 'chemin signale',
            sources: ['RQRR', 'OSM'],
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [reported], saved_perfect_matches: 0 };
            }
            if (event === 'streetValidation.action') {
                return SUMMARY;
            }
            return event === 'rqrr.reportedNames' ? [reported.rqrr_name] : [];
        });
        render(renderPanel(undefined));

        fireEvent.click(await screen.findByRole('button', { name: 'Confirmer' }));
        // Not complete while the reported street is not combined
        expect(screen.queryByTitle('Aucune rue à confirmer, à corriger ou incomplète')).toBeNull();

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: reported.normalized,
                action: 'keep',
            })
        );
    });

    test('lists apart a street whose RQRR segments are all postponed', async () => {
        const postponed = {
            name: 'Place Proposée',
            rqrr_name: 'Place Proposée',
            normalized: 'place proposee',
            sources: ['RQRR', 'QO'],
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [postponed], saved_perfect_matches: 0 };
            }
            return event === 'rqrr.postponedNames' ? [postponed.rqrr_name] : [];
        });
        render(renderPanel(undefined));

        // Listed, but not to confirm as the streets missing from a required source
        expect(await screen.findByText(postponed.name)).toBeDefined();
        expect(screen.queryByRole('button', { name: 'Confirmer' })).toBeNull();
    });

    test('replaces the name of a reported street by a proposed street', async () => {
        const reported = {
            name: 'MacKenzie Court',
            rqrr_name: 'MacKenzie Court',
            normalized: 'mackenzie court',
            sources: ['RQRR', 'RQA'],
        };
        const candidate = {
            name: 'Court Mackenzie',
            normalized: 'court mackenzie',
            sources: ['PR', 'OSM'],
            core_similarity: 100,
            global_similarity: 60,
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [reported], saved_perfect_matches: 0 };
            }
            if (event === 'streetValidation.street') {
                return { candidates: [candidate] };
            }
            if (event === 'streetValidation.action') {
                return SUMMARY;
            }
            return event === 'rqrr.reportedNames' ? [reported.rqrr_name] : [];
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: reported.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        expect(await details.findByText(/^Tronçons signalés au MTMD/)).toBeDefined();
        fireEvent.click(await details.findByRole('button', { name: 'Remplacer par' }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: reported.normalized,
                action: 'replace',
                target: candidate.normalized,
                similarity: [candidate.core_similarity, candidate.global_similarity],
                viaSearch: false,
            })
        );
    });

    test('replaces the name of a street by a street found by its name', async () => {
        const found = { name: 'Rue des Pins', normalized: 'rue des pins', sources: ['PR'] };
        vi.mocked(request).mockImplementation(async (event: string) => {
            switch (event) {
                case 'streetValidation.summary':
                    return { ...SUMMARY, queue: [TO_CONFIRM], saved_perfect_matches: 0 };
                case 'streetValidation.street':
                    return { candidates: [] };
                case 'streetValidation.search':
                    return [found];
                default:
                    return event === 'streetValidation.action' ? SUMMARY : [];
            }
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: TO_CONFIRM.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        fireEvent.change(await details.findByLabelText('Chercher une autre rue'), {
            target: { value: 'pins' },
        });
        fireEvent.click(await details.findByRole('button', { name: 'Remplacer par' }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: TO_CONFIRM.normalized,
                action: 'replace',
                target: found.normalized,
                viaSearch: true,
            })
        );
        detailsElement.remove();
    });

    test.each([
        { description: 'ignores', button: 'Ignorer', action: 'ignoreMunicipality' },
        { description: 'postpones', button: 'Reporter', action: 'future' },
    ])('$description a street missing from the RQRR', async ({ button, action }) => {
        const proposed = {
            name: 'Rue Proposée',
            rqrr_name: null,
            normalized: 'rue proposee',
            sources: ['OSM'],
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [proposed], saved_perfect_matches: 0 };
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        render(renderPanel(undefined));

        fireEvent.click(await screen.findByRole('button', { name: button }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: proposed.normalized,
                action,
            })
        );
        expect(screen.queryByRole('button', { name: 'Confirmer' })).toBeNull();
    });

    test.each([
        { description: 'to check', list: 'to_check' },
        { description: 'missing from a required source', list: 'queue' },
    ])('corrects by hand the name of a street $description', async ({ list }) => {
        const misspelled = {
            name: 'Rue St Jean Batiste',
            rqrr_name: null,
            normalized: 'rue saint jean batiste',
            sources: ['PR'],
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, [list]: [misspelled], saved_perfect_matches: 0 };
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        render(renderPanel(undefined));

        fireEvent.click(await screen.findByRole('button', { name: 'Corriger le nom…' }));
        const field = screen.getByLabelText<HTMLInputElement>('Nom corrigé');
        expect(field.value).toEqual(misspelled.name);
        fireEvent.input(field, { target: { value: 'Rue Saint-Jean-Baptiste' } });
        fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }));

        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
        expect(request).toHaveBeenCalledWith('streetValidation.action', {
            municipalityCode: MUNICIPALITY_CODE,
            normalized: misspelled.normalized,
            action: 'edit',
            name: 'Rue Saint-Jean-Baptiste',
        });
    });

    test('marks a street as errored with its reason', async () => {
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [TO_CONFIRM], saved_perfect_matches: 0 };
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        render(renderPanel(undefined));

        fireEvent.click(await screen.findByRole('button', { name: 'Mettre en erreur…' }));
        fireEvent.input(screen.getByLabelText('Raison'), { target: { value: 'Nom du RQA' } });
        fireEvent.click(screen.getByRole('button', { name: 'Enregistrer' }));

        await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
        expect(request).toHaveBeenCalledWith('streetValidation.action', {
            municipalityCode: MUNICIPALITY_CODE,
            normalized: TO_CONFIRM.normalized,
            action: 'error',
            reason: 'Nom du RQA',
        });
    });

    test('lists the errored streets with their reason and undoes an error', async () => {
        const errored = {
            normalized: 'rue du moulin',
            name: 'Rue du Moulin',
            reason: 'Nom du RQA',
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, saved_perfect_matches: 0 };
            }
            if (event === 'combinedStreets.errored') {
                return [errored, { normalized: 'rue du lac', name: 'Rue du Lac', reason: null }];
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        render(renderPanel(undefined));

        const reason = await screen.findByText('Nom du RQA');
        const list = within(reason.closest('ul') as HTMLElement);
        expect(list.getByText('Rue du Lac')).toBeDefined();
        // Sorted by name: Rue du Lac, then Rue du Moulin
        fireEvent.click(list.getAllByRole('button', { name: 'Annuler' })[1]);

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: errored.normalized,
                action: 'undoError',
            })
        );
    });

    test('confirms in the left panel the street to confirm selected on the map', async () => {
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [TO_CONFIRM], saved_perfect_matches: 0 };
            }
            if (event === 'streetValidation.street') {
                return { candidates: [] };
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: TO_CONFIRM.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        expect(await details.findByRole('heading', { name: TO_CONFIRM.name })).toBeDefined();
        fireEvent.click(details.getByRole('button', { name: 'Confirmer' }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: TO_CONFIRM.normalized,
                action: 'keep',
            })
        );
        detailsElement.remove();
    });

    test('undoes in the left panel the confirmation of the street selected on the map', async () => {
        const confirmed = {
            id: 1,
            normalized: 'terminus cartier',
            corrected: null,
            rqrr_name: 'Terminus Cartier',
            is_in_rqrr: true,
            is_ignored: false,
            confirmed: false,
            split_from: null,
            manual_actions: ['Confirmée manuellement'],
            is_confirmed_by_user: true,
            language: 'fr',
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, saved_perfect_matches: 0 };
            }
            if (event === 'combinedStreets.list') {
                return [confirmed];
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: confirmed.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        fireEvent.click(await details.findByRole('button', { name: 'Annuler la confirmation' }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: confirmed.normalized,
                action: 'unconfirm',
            })
        );
        detailsElement.remove();
    });

    test('undoes in the left panel a replacement by the street selected on the map', async () => {
        const target = {
            id: 2,
            normalized: 'court mackenzie',
            corrected: null,
            rqrr_name: 'Court Mackenzie',
            is_in_rqrr: true,
            is_ignored: false,
            confirmed: true,
            split_from: null,
            manual_actions: [],
            is_confirmed_by_user: false,
            language: 'fr',
        };
        const replaced = {
            normalized: 'mackenzie court',
            action: 'replace',
            name: 'MacKenzie Court',
            target: 'Court Mackenzie',
            combined_street_id: target.id,
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, saved_perfect_matches: 0 };
            }
            if (event === 'combinedStreets.list') {
                return [target];
            }
            if (event === 'combinedStreets.linked') {
                return [replaced];
            }
            return event === 'streetValidation.action' ? SUMMARY : [];
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: target.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        expect(
            await details.findByText('MacKenzie Court: Remplacée par Court Mackenzie')
        ).toBeDefined();
        fireEvent.click(details.getByRole('button', { name: 'Annuler' }));

        await waitFor(() =>
            expect(request).toHaveBeenCalledWith('streetValidation.action', {
                municipalityCode: MUNICIPALITY_CODE,
                normalized: replaced.normalized,
                action: 'unlink',
            })
        );
        detailsElement.remove();
    });

    test('does not confirm a street whose name has invalid parentheses', async () => {
        const invalid = {
            name: 'Canton des Essais (Non-divisée)',
            rqrr_name: 'Canton des Essais (Non-divisée)',
            normalized: 'canton des essais (non-divisee)',
            sources: ['RQRR', 'OSM'],
            has_invalid_parentheses: true,
        };
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...SUMMARY, queue: [invalid], saved_perfect_matches: 0 };
            }
            return event === 'streetValidation.street' ? { candidates: [] } : [];
        });
        const detailsElement = document.body.appendChild(document.createElement('div'));
        const selected = { key: invalid.normalized, detailsElement };
        render(renderPanel(undefined, vi.fn(), TWO_DIFFERING, selected));

        const details = within(detailsElement);
        expect(await details.findByRole('heading', { name: invalid.name })).toBeDefined();
        expect(
            details.getByText(/^Parenthèses qui ne sont pas un discriminant connu/)
        ).toBeDefined();
        expect(details.queryByRole('button', { name: 'Confirmer' })).toBeNull();
        expect(details.getByRole('button', { name: 'Ignorer' })).toBeDefined();
        expect(details.getByRole('button', { name: 'Reporter' })).toBeDefined();
        detailsElement.remove();
    });

    test.each([
        {
            description:
                'validates again before showing a municipality with nothing left as complete',
            saved: { ...SUMMARY, fully_validated: false },
            expectedStarts: [[START_EVENT, MUNICIPALITY_CODE]],
        },
        {
            description: 'does not validate again a municipality with a street left to confirm',
            saved: { ...SUMMARY, fully_validated: undefined, queue: [TO_CONFIRM] },
            expectedStarts: [],
        },
        {
            description: 'does not validate again a municipality whose whole validation ran',
            saved: SUMMARY,
            expectedStarts: [],
        },
    ])('$description', async ({ saved, expectedStarts }) => {
        vi.mocked(request).mockImplementation(async (event: string) => {
            if (event === 'streetValidation.summary') {
                return { ...saved, saved_perfect_matches: 0 };
            }
            return event === START_EVENT ? { ...SUMMARY, saved_perfect_matches: 0 } : [];
        });
        render(renderPanel(undefined));

        // The mark of a complete municipality, only when nothing is left once the whole validation ran
        if (saved.queue.length === 0) {
            await screen.findByTitle('Aucune rue à confirmer, à corriger ou incomplète');
        } else {
            await screen.findByRole('button', { name: 'Confirmer' });
            expect(
                screen.queryByTitle('Aucune rue à confirmer, à corriger ou incomplète')
            ).toBeNull();
        }
        expect(vi.mocked(request).mock.calls.filter(([event]) => event === START_EVENT)).toEqual(
            expectedStarts
        );
    });
});
