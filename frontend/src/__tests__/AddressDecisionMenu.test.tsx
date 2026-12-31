import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import AddressDecisionMenu, {
    type DecidedAddress,
    NO_DECISION,
    type SavedDecision,
} from '../components/AddressDecisionMenu.js';
import { request } from '../socket.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): a plain button, no note
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({ children, onClick }: React.ComponentProps<'button'>) =>
            createElement('button', { onClick }, children),
    };
});
vi.mock('@awesome.me/webawesome/dist/react/textarea/index.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn(() => Promise.resolve(null)) }));

/** RQA address with this id */
const rqaAddress = (id: string): DecidedAddress => ({
    source: 'rqa',
    identifiant_unique_adresse: id,
});

/** Request saving the postponement of the RQA address with this id */
const postponement = (id: string) => [
    'addresses.decide',
    { ...rqaAddress(id), action: 'postpone', reason: '' },
];

/** Saved decision with these values, without action, report nor reason otherwise */
const decision = (values: Partial<SavedDecision>): SavedDecision => ({ ...NO_DECISION, ...values });

const RQA_REPORT = 'À signaler au RQA (exporté dans les signalements RQA)';

describe('AddressDecisionMenu: ignored civic number', () => {
    afterEach(cleanup);

    test.each([
        { description: 'ignored', action: 'ignore' as const, warnings: 1 },
        { description: 'postponed', action: 'postpone' as const, warnings: 0 },
        { description: 'without decision', action: null, warnings: 0 },
    ])('warns that its units are ignored together: $description', ({ action, warnings }) => {
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['ignore', 'postpone']}
                saved={action ? decision({ action }) : undefined}
                onChange={vi.fn()}
                onError={vi.fn()}
            />
        );
        expect(screen.queryAllByText(/^Tout le numéro civique est ignoré/)).toHaveLength(warnings);
    });
});

describe('AddressDecisionMenu with other units', () => {
    const onChange = vi.fn();
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['accept_without_pr', 'ignore', 'postpone']}
                otherUnits={[rqaAddress('1'), rqaAddress('2')]}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
    });
    afterEach(cleanup);

    test('saves the decision as soon as it is selected, on the address only by default', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'postpone' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([postponement('6')]);
        expect(onChange).toHaveBeenCalledWith(decision({ action: 'postpone' }));
    });

    test('saves the decision on the other units too when asked', async () => {
        fireEvent.click(screen.getByRole('checkbox'));
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'postpone' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            postponement('6'),
            postponement('1'),
            postponement('2'),
        ]);
    });

    test.each(['accept_without_pr', 'ignore'])(
        'does not save %s on the other units, which it already covers',
        async (action) => {
            fireEvent.click(screen.getByRole('checkbox'));
            fireEvent.change(screen.getByRole('combobox'), { target: { value: action } });
            await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
            expect(vi.mocked(request).mock.calls).toEqual([
                ['addresses.decide', { ...rqaAddress('6'), action, reason: '' }],
            ]);
        }
    );
});

describe('AddressDecisionMenu with a saved action', () => {
    const postponed = decision({ action: 'postpone', reason: 'chantier' });
    const onChange = vi.fn();
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['ignore', 'postpone', 'report']}
                saved={postponed}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
    });
    afterEach(cleanup);

    test('shows the saved action selected, the report as a checkbox apart from the actions', () => {
        const menu = screen.getByRole('combobox') as HTMLSelectElement;
        expect(menu.value).toBe('postpone');
        expect([...menu.options].map((option) => option.value)).toEqual(['', 'ignore', 'postpone']);
        const report = screen.getByRole('checkbox', { name: RQA_REPORT }) as HTMLInputElement;
        expect(report.checked).toBe(false);
    });

    test('cancels the action with the empty choice, without report', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: '' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([['addresses.undoAction', rqaAddress('6')]]);
        expect(onChange).toHaveBeenCalledWith(undefined);
    });

    test('another action replaces it, without its reason', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'ignore' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...rqaAddress('6'), action: 'ignore', reason: '' }],
        ]);
        expect(onChange).toHaveBeenCalledWith({ ...postponed, action: 'ignore', reason: null });
    });

    test('a checked report is added to it, without reason', async () => {
        fireEvent.click(screen.getByRole('checkbox', { name: RQA_REPORT }));
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...rqaAddress('6'), action: 'report', reason: '' }],
        ]);
        expect(onChange).toHaveBeenCalledWith({ ...postponed, report: true });
    });
});

describe('AddressDecisionMenu with saved reports', () => {
    const reported = decision({
        action: 'ignore',
        report: true,
        report_mamh: true,
        report_mamh_reason: 'Adresse à retirer',
    });
    const onChange = vi.fn();
    const renderMenu = (saved: SavedDecision) =>
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['ignore', 'postpone', 'report', 'report_mamh']}
                saved={saved}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
    });
    afterEach(cleanup);

    test('shows each report checked, with its own reason and the suggested reasons', () => {
        const { container } = renderMenu(reported);
        const reasons = screen.getAllByRole('combobox').slice(1) as HTMLInputElement[];
        expect(
            (screen.getAllByRole('checkbox') as HTMLInputElement[]).map((box) => box.checked)
        ).toEqual([true, true]);
        expect(reasons.map((reason) => reason.value)).toEqual(['', 'Adresse à retirer']);
        expect(
            [...container.querySelectorAll('datalist option')].map((option) =>
                option.getAttribute('value')
            )
        ).toEqual(["N'existe plus", "N'existe pas"]);
    });

    test('an unchecked report is cancelled alone, with its reason', async () => {
        renderMenu(reported);
        fireEvent.click(screen.getAllByRole('checkbox')[1]);
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.undoReport', { ...rqaAddress('6'), report: 'report_mamh' }],
        ]);
        expect(onChange).toHaveBeenCalledWith({
            ...reported,
            report_mamh: false,
            report_mamh_reason: null,
        });
    });

    test('the action is cancelled alone, the reports kept', async () => {
        renderMenu(reported);
        fireEvent.change(screen.getAllByRole('combobox')[0], { target: { value: '' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([['addresses.undoAction', rqaAddress('6')]]);
        expect(onChange).toHaveBeenCalledWith({ ...reported, action: null });
    });

    test('the reason of a report is saved on this report', async () => {
        renderMenu(reported);
        fireEvent.change(screen.getAllByRole('combobox')[1], {
            target: { value: "N'existe plus" },
        });
        fireEvent.click(screen.getByRole('button', { name: 'Enregistrer la raison' }));
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...rqaAddress('6'), action: 'report', reason: "N'existe plus" }],
        ]);
        expect(onChange).toHaveBeenCalledWith({ ...reported, report_reason: "N'existe plus" });
    });

    test('the report of a kept address, reported to the RQA, cannot be unchecked', () => {
        renderMenu(decision({ action: 'keep', report: true }));
        const report = screen.getByRole('checkbox', { name: RQA_REPORT }) as HTMLInputElement;
        expect(report.checked).toBe(true);
        expect(report.disabled).toBe(true);
    });

    test.each([
        {
            description: 'cancelled',
            selected: '',
            expectedRequest: ['addresses.undoAction', rqaAddress('6')],
            expectedAction: null,
        },
        {
            description: 'replaced by another one',
            selected: 'postpone',
            expectedRequest: postponement('6'),
            expectedAction: 'postpone',
        },
    ])(
        'a kept address whose action is $description is no longer reported to the RQA',
        async ({ selected, expectedRequest, expectedAction }) => {
            const kept = decision({
                action: 'keep',
                report: true,
                report_reason: 'Dans la DGEQ',
                report_mamh: true,
            });
            render(
                <AddressDecisionMenu
                    address={rqaAddress('6')}
                    title="Que faire de cette adresse ?"
                    actions={['keep', 'postpone', 'report', 'report_mamh']}
                    saved={kept}
                    onChange={onChange}
                    onError={vi.fn()}
                />
            );
            fireEvent.change(screen.getAllByRole('combobox')[0], { target: { value: selected } });
            await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
            expect(vi.mocked(request).mock.calls).toEqual([expectedRequest]);
            expect(onChange).toHaveBeenCalledWith({
                ...kept,
                action: expectedAction,
                report: false,
                report_reason: null,
            });
        }
    );
});

describe('AddressDecisionMenu with a RQA address to accept', () => {
    afterEach(cleanup);

    test.each([
        { description: 'RQA point accepted', action: 'accept_rqa' as const },
        { description: 'RQA address on another street name', action: 'accept_rqa_street' as const },
    ])('$description: saved with the id of the RQA address', async ({ action }) => {
        vi.mocked(request).mockClear();
        const onChange = vi.fn();
        const address: DecidedAddress = {
            source: 'pr',
            id_provinc: '0102',
            numero: 564,
            odonyme: 'Chemin MARCONI',
        };
        render(
            <AddressDecisionMenu
                address={address}
                title="Que faire de cette adresse ?"
                actions={[action, 'postpone']}
                acceptedRqaId="rqa-564"
                onChange={onChange}
                onError={vi.fn()}
            />
        );
        fireEvent.change(screen.getByRole('combobox'), { target: { value: action } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...address, accepted_rqa_id: 'rqa-564', action, reason: '' }],
        ]);
    });
});

describe('AddressDecisionMenu of an OSM address', () => {
    /** Decisions of the menu, in the order of their checkboxes */
    const FLAGS = ['accept_osm_but_update_pr', 'force_osm'] as const;
    const prAddress: DecidedAddress = {
        source: 'pr',
        id_provinc: '0102',
        numero: 10,
        odonyme: 'Allée Cummings',
    };
    const onChange = vi.fn();
    const renderMenu = (saved?: SavedDecision) =>
        render(
            <AddressDecisionMenu
                address={prAddress}
                title="L’adresse OSM du 10 est-elle la bonne ?"
                actions={[...FLAGS]}
                saved={saved}
                acceptedOsmId="node/1"
                onChange={onChange}
                onError={vi.fn()}
            />
        );
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
    });
    afterEach(cleanup);

    // The decisions accepting the OSM address, each one with the request cancelling it
    const osmDecisions = [
        { flag: 'accept_osm_but_update_pr' as const, undoRequest: 'addresses.unacceptOsm' },
        { flag: 'force_osm' as const, undoRequest: 'addresses.unforceOsm' },
    ];

    test.each(osmDecisions)(
        '$flag is a checkbox under the title, saved with the id of the OSM address',
        async ({ flag }) => {
            renderMenu();
            expect(screen.queryByRole('combobox')).toBeNull();
            expect(screen.getByText('L’adresse OSM du 10 est-elle la bonne ?')).toBeTruthy();
            fireEvent.click(screen.getAllByRole('checkbox')[FLAGS.indexOf(flag)]);
            await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
            expect(vi.mocked(request).mock.calls).toEqual([
                [
                    'addresses.decide',
                    { ...prAddress, accepted_osm_id: 'node/1', action: flag, reason: '' },
                ],
            ]);
            expect(onChange).toHaveBeenCalledWith(decision({ [flag]: true }));
        }
    );

    test.each(osmDecisions)(
        '$flag is cancelled apart, the action of the address kept',
        async ({ flag, undoRequest }) => {
            const accepted = decision({ action: 'accept_out_of_sequence', [flag]: true });
            renderMenu(accepted);
            fireEvent.click(screen.getAllByRole('checkbox')[FLAGS.indexOf(flag)]);
            await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
            expect(vi.mocked(request).mock.calls).toEqual([[undoRequest, prAddress]]);
            expect(onChange).toHaveBeenCalledWith({ ...accepted, [flag]: false });
        }
    );

    test.each(osmDecisions)('$flag alone is cancelled without decision left', async ({ flag }) => {
        renderMenu(decision({ [flag]: true }));
        fireEvent.click(screen.getAllByRole('checkbox')[FLAGS.indexOf(flag)]);
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(onChange).toHaveBeenCalledWith(undefined);
    });
});
