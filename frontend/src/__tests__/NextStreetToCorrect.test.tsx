import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import type { StreetDifference } from '../components/combinedStreetModels.js';
import NextStreetToCorrect from '../components/NextStreetToCorrect.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): a plain button instead
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    type Props = { onClick?: () => void; children?: React.ReactNode };
    return {
        default: ({ onClick, children }: Props) => createElement('button', { onClick }, children),
    };
});

const street = (source: 'rqrr' | 'osm', id: number, south: number): StreetDifference => ({
    source,
    id,
    bounds: [-73.6, south, -73.5, south + 0.01],
});
const SOUTH = street('osm', 3, 45.1);
const NORTH = street('rqrr', 7, 45.3);
const STREETS = [NORTH, SOUTH];
const ADVANCE_OPTION = 'Passer à la suivante après une décision';

describe('NextStreetToCorrect', () => {
    afterEach(() => {
        cleanup();
        localStorage.clear();
    });

    const panel = (
        selected: Pick<StreetDifference, 'source' | 'id'> | undefined,
        decidedVersion: number,
        onSelect: (street: StreetDifference) => void
    ) => (
        <NextStreetToCorrect
            streets={STREETS}
            selected={selected}
            decidedVersion={decidedVersion}
            onSelect={onSelect}
        />
    );

    test('selects the southernmost street, then the next one', () => {
        const onSelect = vi.fn();
        const { rerender } = render(panel(undefined, 0, onSelect));
        expect(screen.getByText('2 à corriger')).not.toBeNull();
        fireEvent.click(screen.getByRole('button'));
        expect(onSelect).toHaveBeenLastCalledWith(SOUTH);

        rerender(panel(SOUTH, 0, onSelect));
        fireEvent.click(screen.getByRole('button'));
        expect(onSelect).toHaveBeenLastCalledWith(NORTH);
    });

    test.each([
        {
            description: 'selected street to correct: the next one is selected',
            selected: SOUTH,
            advances: true,
            expected: [[NORTH]],
        },
        {
            description: 'option turned off: nothing is selected',
            selected: SOUTH,
            advances: false,
            expected: [],
        },
        {
            description: 'selected street not to correct: nothing is selected',
            selected: { source: 'osm' as const, id: 99 },
            advances: true,
            expected: [],
        },
    ])('after a decision, $description', ({ selected, advances, expected }) => {
        const onSelect = vi.fn();
        const { rerender } = render(panel(selected, 0, onSelect));
        if (!advances) {
            fireEvent.click(screen.getByRole('checkbox', { name: ADVANCE_OPTION }));
        }
        rerender(panel(selected, 1, onSelect));
        expect(onSelect.mock.calls).toEqual(expected);
    });

    test('keeps the option turned off', () => {
        const first = render(panel(undefined, 0, vi.fn()));
        fireEvent.click(screen.getByRole('checkbox', { name: ADVANCE_OPTION }));
        first.unmount();

        render(panel(undefined, 0, vi.fn()));
        const option = screen.getByRole('checkbox', { name: ADVANCE_OPTION }) as HTMLInputElement;
        expect(option.checked).toBe(false);
    });
});
