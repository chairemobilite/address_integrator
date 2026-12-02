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

describe('StreetDifferenceActions without difference', () => {
    afterEach(cleanup);

    test.each([
        {
            description: 'RQRR segment: the reports are offered',
            source: 'rqrr' as const,
            expectedChoices: [
                '',
                'removed',
                'geometry',
                'missing_discriminator',
                'qo_discriminator',
                'odonym',
                'other_street',
            ],
        },
        {
            description: 'OSM street: nothing is offered',
            source: 'osm' as const,
            expectedChoices: [],
        },
    ])('$description', async ({ source, expectedChoices }) => {
        const { container } = render(
            <StreetDifferenceActions
                source={source}
                id={1}
                groupIds={[]}
                isGrouped={false}
                hasDifference={false}
                hasGeometryDifference={false}
                missesDiscriminator={false}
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
