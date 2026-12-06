import { loadEnv } from 'vite';
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

// Port of the Rust Socket.IO server (rust/backend/src/bin/api_server.rs): the one set by `--api-port` (see dev.js),
// else the API_PORT of the root .env, which the server reads too
const apiPort = process.env.API_PORT ?? loadEnv('', '..', 'API_PORT').API_PORT ?? '3001';

export default defineConfig({
    plugins: [react()],
    // The root .env is shared with the backend: only the variables with these prefixes reach the browser
    envDir: '..',
    envPrefix: ['VITE_', 'EDIT_OSM_IN_ID_EDITOR_URL'],
    // MapLibre loads its worker (maplibre-gl-worker.mjs) relative to its own module URL,
    // which does not exist in Vite's pre-bundled dependencies directory
    optimizeDeps: { exclude: ['maplibre-gl'] },
    server: {
        proxy: {
            '/socket.io': { target: `http://127.0.0.1:${apiPort}`, ws: true },
        },
    },
    test: {
        environment: 'jsdom',
        // The components and the functions building texts need the translations
        setupFiles: ['./src/i18n.ts'],
    },
});
