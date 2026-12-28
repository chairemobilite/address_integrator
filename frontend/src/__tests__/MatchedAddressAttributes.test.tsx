import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import MatchedAddressAttributes, {
    type MatchedAddress,
} from '../components/MatchedAddressAttributes.js';

// jsdom does not provide ElementInternals (Web Awesome form controls): a plain button, no note
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', async () => {
    const { createElement } = await import('react');
    return {
        default: ({ children, onClick }: React.ComponentProps<'button'>) =>
            createElement('button', { onClick }, children),
    };
});
vi.mock('@awesome.me/webawesome/dist/react/textarea/index.js', () => ({ default: () => null }));

/** Combined address of the property registry unit 1 */
const address = (numero: number, odonyme: string): MatchedAddress => ({
    id_provinc: '1',
    numero,
    etiquette: String(numero),
    odonyme,
    combinee: true,
    code: 65005,
});

describe('MatchedAddressAttributes', () => {
    afterEach(cleanup);

    test('shows an address on another street of the same unit apart, with its street', () => {
        const otherStreet = address(355, 'Rue les Érables');
        const onSelect = vi.fn();
        render(
            <MatchedAddressAttributes
                address={address(8, 'Rue les Pins')}
                samePoint={[address(12, 'Rue les Pins'), otherStreet]}
                onSelect={onSelect}
                onOpenStreet={vi.fn()}
                sources={undefined}
                onDecision={vi.fn()}
                onError={vi.fn()}
            />
        );
        expect(screen.getByRole('heading').textContent?.trim()).toBe('8, 12 Rue les Pins');
        fireEvent.click(screen.getByText('355 Rue les Érables'));
        expect(onSelect).toHaveBeenCalledWith(otherStreet);
    });

    test.each([
        {
            description: 'missing from OSM, unit on several streets',
            properties: { osm: 'absente' as const, plusieurs_rues: true },
            errors: 1,
        },
        {
            description: 'missing from OSM, not on the point of a unit',
            properties: { osm: 'absente' as const, point_hors_role: true },
            errors: 1,
        },
        {
            description: 'in OSM, unit on several streets',
            properties: { osm: 'presente' as const, plusieurs_rues: true },
            errors: 0,
        },
        {
            description: 'in OSM, not on the point of a unit',
            properties: { osm: 'presente' as const, point_hors_role: true },
            errors: 0,
        },
        {
            description: 'missing from OSM, on the point of a unit on one street',
            properties: { osm: 'absente' as const, plusieurs_rues: false, point_hors_role: false },
            errors: 0,
        },
    ])(
        'asks to add by hand an address without its own point in the property registry: $description',
        ({ properties, errors }) => {
            render(
                <MatchedAddressAttributes
                    address={{ ...address(355, 'Rue les Érables'), ...properties }}
                    samePoint={[]}
                    onSelect={vi.fn()}
                    onOpenStreet={vi.fn()}
                    sources={undefined}
                    onDecision={vi.fn()}
                    onError={vi.fn()}
                />
            );
            expect(screen.queryAllByText(/^Non envoyée à OSM/)).toHaveLength(errors);
        }
    );
});
