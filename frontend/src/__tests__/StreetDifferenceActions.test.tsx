import React from 'react';
import { afterEach, describe, expect, test, vi } from 'vitest';
import { cleanup, render, waitFor } from '@testing-library/react';
import { screen } from '@testing-library/dom';

import StreetDifferenceActions from '../components/StreetDifferenceActions.js';

// jsdom does not provide ElementInternals (Web Awesome form controls)
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/textarea/index.js', () => ({ default: () => null }));
// Neither ignored nor reported
vi.mock('../socket.js', () => ({ request: vi.fn(() => Promise.resolve(null)) }));

const RQRR_REPORTS = [
    'removed',
    'geometry',
    'rqrr_missing_discriminator',
    'qo_discriminator',
    'odonym',
    'other_street',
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
            description: 'RQRR segment with a difference: it can be ignored',
            source: 'rqrr' as const,
            hasDifference: true,
            missesDiscriminator: false,
            expectedChoices: ['', 'ignore', ...RQRR_REPORTS],
        },
        {
            description: 'OSM street with a difference: it can be ignored',
            source: 'osm' as const,
            hasDifference: true,
            missesDiscriminator: false,
            expectedChoices: ['', 'ignore', 'missing', 'osm_fix'],
        },
        {
            description: 'OSM street missing the RQRR discriminator: it cannot be ignored',
            source: 'osm' as const,
            hasDifference: true,
            missesDiscriminator: true,
            expectedChoices: ['', 'missing', 'osm_fix'],
        },
    ])('$description', async ({ source, hasDifference, missesDiscriminator, expectedChoices }) => {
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
    });
});
