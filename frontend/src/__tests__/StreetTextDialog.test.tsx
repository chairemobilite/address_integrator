import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import StreetTextDialog from '../components/StreetTextDialog.js';
import type { ListedStreet } from '../components/StreetList.js';

vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({ onClick, disabled, children }: React.ComponentProps<'button'>) =>
            createElement('button', { onClick, disabled }, children),
    };
});
vi.mock('@awesome.me/webawesome/dist/react/dialog/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { open: boolean; children?: React.ReactNode };
    return {
        default: ({ open, children }: Props) => open && createElement('div', {}, children),
    };
});
vi.mock('@awesome.me/webawesome/dist/react/input/index.js', async () => {
    const { createElement } = await import('react');
    type Props = Pick<React.ComponentProps<'input'>, 'value' | 'onInput'> & { label: string };
    return {
        default: ({ label, value, onInput }: Props) =>
            createElement('input', { 'aria-label': label, value, onInput, readOnly: true }),
    };
});

const FIELD = 'Nom corrigé';
const STREET: ListedStreet = {
    key: 'rue st jean',
    name: 'Rue St Jean',
    rqrrName: null,
    sources: ['PR'],
};

const renderDialog = (onSave: (text: string) => Promise<unknown>) =>
    render(
        <StreetTextDialog
            street={STREET}
            title="Corriger le nom"
            description="La rue est combinée avec le nom corrigé."
            label={FIELD}
            initialText={STREET.name}
            onSave={onSave}
            onClose={vi.fn()}
        />
    );

const enter = (text: string) =>
    fireEvent.input(screen.getByLabelText(FIELD), { target: { value: text } });
const saveButton = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Enregistrer' });

describe('StreetTextDialog', () => {
    afterEach(cleanup);

    test.each([
        { description: 'unchanged text', text: ` ${STREET.name} `, expectedDisabled: true },
        { description: 'empty text', text: '', expectedDisabled: true },
        { description: 'spaces only', text: '  ', expectedDisabled: true },
        { description: 'another text', text: 'Rue Saint-Jean', expectedDisabled: false },
    ])('save button, $description: disabled is $expectedDisabled', ({ text, expectedDisabled }) => {
        renderDialog(vi.fn());
        // Nothing to save before the text is changed
        expect(saveButton().disabled).toEqual(true);

        enter(text);

        expect(saveButton().disabled).toEqual(expectedDisabled);
    });

    test('saves once, then shows the server error and keeps the text to correct it', async () => {
        let refuse: (error: Error) => void = () => {};
        const onSave = vi.fn(
            () =>
                new Promise((_resolve, reject) => {
                    refuse = reject;
                })
        );
        renderDialog(onSave);
        enter(' Rue Saint-Jean (A) (B) ');

        fireEvent.click(saveButton());

        expect(onSave.mock.calls).toEqual([['Rue Saint-Jean (A) (B)']]);
        expect(saveButton().disabled).toEqual(true);

        refuse(new Error('Parentheses are only for the discriminator'));

        await screen.findByText('Parentheses are only for the discriminator');
        expect(saveButton().disabled).toEqual(false);
        expect(screen.getByLabelText<HTMLInputElement>(FIELD).value).toEqual(
            ' Rue Saint-Jean (A) (B) '
        );
    });
});
