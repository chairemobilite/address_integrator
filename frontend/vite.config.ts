import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

// Port of the Rust Socket.IO server (rust/backend/src/bin/api_server.rs)
const apiPort = process.env.API_PORT ?? '3001';

export default defineConfig({
    plugins: [react()],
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
    },
});
