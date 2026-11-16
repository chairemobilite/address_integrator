import React from 'react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import AddressDecisionMenu, { type DecidedAddress } from '../components/AddressDecisionMenu.js';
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

describe('AddressDecisionMenu with other units', () => {
    const onChange = vi.fn();
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['accept_without_pr', 'postpone']}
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
        expect(onChange).toHaveBeenCalledWith({
            action: 'postpone',
            report: false,
            report_mamh: false,
            force_osm: false,
            reason: null,
        });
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

    test('does not save accept_without_pr on the other units', async () => {
        fireEvent.click(screen.getByRole('checkbox'));
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'accept_without_pr' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...rqaAddress('6'), action: 'accept_without_pr', reason: '' }],
        ]);
    });
});

describe('AddressDecisionMenu with a saved decision', () => {
    const onChange = vi.fn();
    beforeEach(() => {
        vi.mocked(request).mockClear();
        onChange.mockClear();
        render(
            <AddressDecisionMenu
                address={rqaAddress('6')}
                title="Que faire de cette adresse ?"
                actions={['ignore', 'postpone', 'report']}
                saved={{
                    action: 'postpone',
                    report: false,
                    report_mamh: false,
                    force_osm: false,
                    reason: 'chantier',
                }}
                onChange={onChange}
                onError={vi.fn()}
            />
        );
    });
    afterEach(cleanup);

    test('shows the saved decision selected, every decision still offered', () => {
        const menu = screen.getByRole('combobox') as HTMLSelectElement;
        expect(menu.value).toBe('postpone');
        expect([...menu.options].map((option) => option.value)).toEqual([
            '',
            'ignore',
            'postpone',
            'report',
        ]);
    });

    test('cancels the decision with the empty choice', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: '' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.undoDecision', rqaAddress('6')],
        ]);
        expect(onChange).toHaveBeenCalledWith(undefined);
    });

    test.each([
        {
            description: 'another decision replaces it, its reason kept',
            action: 'ignore',
            expected: {
                action: 'ignore',
                report: false,
                report_mamh: false,
                force_osm: false,
                reason: 'chantier',
            },
        },
        {
            description: 'a report is added to it',
            action: 'report',
            expected: {
                action: 'postpone',
                report: true,
                report_mamh: false,
                force_osm: false,
                reason: 'chantier',
            },
        },
    ])('$description', async ({ action, expected }) => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: action } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            ['addresses.decide', { ...rqaAddress('6'), action, reason: 'chantier' }],
        ]);
        expect(onChange).toHaveBeenCalledWith(expected);
    });
});

describe('AddressDecisionMenu of an OSM address', () => {
    const prAddress: DecidedAddress = {
        source: 'pr',
        id_provinc: '0102',
        numero: 10,
        odonyme: 'Allée Cummings',
    };
    const forced = {
        action: null,
        report: false,
        report_mamh: false,
        force_osm: true,
        reason: null,
    };
    const onChange = vi.fn();
    const renderMenu = (saved?: typeof forced) =>
        render(
            <AddressDecisionMenu
                address={prAddress}
                title="L’adresse OSM du 10 est-elle la bonne ?"
                actions={['force_osm']}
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

    test('force_osm is saved with the id of the OSM address', async () => {
        renderMenu();
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'force_osm' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            [
                'addresses.decide',
                { ...prAddress, accepted_osm_id: 'node/1', action: 'force_osm', reason: '' },
            ],
        ]);
        expect(onChange).toHaveBeenCalledWith(forced);
    });

    test('force_osm alone is cancelled apart, without the other decision of the address', async () => {
        renderMenu(forced);
        fireEvent.change(screen.getByRole('combobox'), { target: { value: '' } });
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([['addresses.unforceOsm', prAddress]]);
        expect(onChange).toHaveBeenCalledWith(undefined);
    });
});
