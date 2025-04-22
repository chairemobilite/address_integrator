import React from 'react';
import { describe, test, expect } from 'vitest';
import { render } from '@testing-library/react';
import { screen } from '@testing-library/dom';
import App from '../App.js';

describe('App', () => {
    test('renders without crashing', () => {
        render(<App />);
        expect(screen.getByText(/Address Validator/i)).toBeDefined();
    });
});
