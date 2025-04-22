import { defineConfig, mergeConfig } from 'vitest/config';
import config from '../vitest.config.js';

export default mergeConfig(
    config,
    defineConfig({
        // Add any shared-specific config here
    })
);
