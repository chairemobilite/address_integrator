import React from 'react';
import { createRoot } from 'react-dom/client';
import '@awesome.me/webawesome/dist/styles/webawesome.css';
import App from './App.js';
import './i18n.js';
import './styles.css';

// Get the root element
const rootElement = document.getElementById('root');

if (!rootElement) {
    throw new Error('Failed to find the root element');
}

// Create a root
const root = createRoot(rootElement);

// Render the app
root.render(
    <React.StrictMode>
        <App />
    </React.StrictMode>
);
