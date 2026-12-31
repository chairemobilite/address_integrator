import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, fireEvent, render } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import MatchedAddressAttributes, {
    type MatchedAddress,
    type SourceRow,
} from '../components/MatchedAddressAttributes.js';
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
vi.mock('../socket.js', () => ({ request: vi.fn() }));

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

    test('accepts the RQA address compared by the server, whatever the other ones of its civic number', () => {
        vi.mocked(request).mockResolvedValueOnce(undefined);
        const row = (id: string, unit: string): SourceRow => ({
            source: 'rqa',
            attributes: [
                ['identifiant_unique_adresse', id],
                ['numero_municipal', 7],
                ['numero_unite', unit],
            ],
            coordinates: null,
        });
        render(
            <MatchedAddressAttributes
                address={{
                    ...address(7, 'Rue les Pins'),
                    combinee: false,
                    raison: 'pr_on_other_street',
                    rqa_comparee: 'rqa-7',
                }}
                samePoint={[]}
                onSelect={vi.fn()}
                onOpenStreet={vi.fn()}
                sources={{ rows: [row('rqa-2-7', '2'), row('rqa-7', '')], street: null }}
                onDecision={vi.fn()}
                onError={vi.fn()}
            />
        );
        fireEvent.change(screen.getAllByRole('combobox')[0], { target: { value: 'accept_rqa' } });
        expect(vi.mocked(request).mock.calls).toEqual([
            [
                'addresses.decide',
                {
                    source: 'pr',
                    id_provinc: '1',
                    numero: 7,
                    odonyme: 'Rue les Pins',
                    accepted_rqa_id: 'rqa-7',
                    action: 'accept_rqa',
                    reason: '',
                },
            ],
        ]);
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
