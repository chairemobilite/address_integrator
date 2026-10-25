import React from 'react';
import { describe, test, expect, vi } from 'vitest';
import { render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import App from '../App.js';

// jsdom provides neither WebGL (MapLibre) nor ElementInternals (Web Awesome form controls)
vi.mock('../components/MunicipalityMap.js', () => ({ default: () => null }));
vi.mock('../components/MunicipalitySearch.js', () => ({ default: () => null }));
vi.mock('@awesome.me/webawesome/dist/react/button/index.js', () => ({ default: () => null }));
vi.mock('../socket.js', () => ({ request: vi.fn() }));

describe('App', () => {
    test('renders without crashing', () => {
        render(<App />);
        expect(screen.getByText(/Validateur d'odonymes et d'adresses/i)).toBeDefined();
    });
});
