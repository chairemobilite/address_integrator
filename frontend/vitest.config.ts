import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

export default defineConfig({
    plugins: [react({ include: /\.(mdx|js|jsx|ts|tsx)$/ })],
    esbuild: {
        include: /\.[jt]sx?$/,
        exclude: [],
        loader: 'tsx',
    },
    test: {
        environment: 'jsdom',
    },
});
