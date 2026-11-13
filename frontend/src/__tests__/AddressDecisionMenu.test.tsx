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

    test('saves the decision on the address only by default', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'postpone' } });
        fireEvent.click(screen.getByText('Enregistrer'));
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([postponement('6')]);
    });

    test('saves the decision on the other units too when asked', async () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'postpone' } });
        fireEvent.click(screen.getByRole('checkbox'));
        fireEvent.click(screen.getByText('Enregistrer'));
        await waitFor(() => expect(onChange).toHaveBeenCalledTimes(1));
        expect(vi.mocked(request).mock.calls).toEqual([
            postponement('6'),
            postponement('1'),
            postponement('2'),
        ]);
    });

    test('does not offer the other units with accept_without_pr', () => {
        fireEvent.change(screen.getByRole('combobox'), { target: { value: 'accept_without_pr' } });
        expect(screen.queryByRole('checkbox')).toBeNull();
    });
});
