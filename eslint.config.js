import tseslint from '@typescript-eslint/eslint-plugin';
import tsParser from '@typescript-eslint/parser';
import js from '@eslint/js';
import globals from 'globals';

export default [
    // Apply to all files
    {
        ignores: ['node_modules/**', 'dist/**', 'build/**', '*.d.ts'],
    },
    // Base JS config
    js.configs.recommended,
    // TypeScript files
    {
        files: ['**/*.ts', '**/*.tsx'],
        languageOptions: {
            parser: tsParser,
            parserOptions: {
                ecmaVersion: 'latest',
                sourceType: 'module'
            },
            globals: {
                ...globals.node,
                ...globals.browser,
                GeoJSON: 'readonly'
            }
        },
        plugins: {
            '@typescript-eslint': tseslint,
        },
        rules: {
            // Include recommended TypeScript rules first
            ...tseslint.configs.recommended.rules,
            
            // Then override with our custom rules
            // Basic formatting rules
            'indent': ['error', 4],
            'quotes': ['error', 'single'],
            'semi': ['error', 'always'],
            'no-console': 'warn',
            'no-undef': 'warn',
            
            // TypeScript specific rules - these will override the recommended rules
            '@typescript-eslint/no-explicit-any': 'warn',
            '@typescript-eslint/explicit-module-boundary-types': 'warn',
            '@typescript-eslint/no-unused-vars': 'warn',
        },
    },
    // JavaScript files
    {
        files: ['**/*.js', '**/*.jsx'],
        languageOptions: {
            ecmaVersion: 'latest',
            sourceType: 'module',
            globals: {
                ...globals.node,
                ...globals.browser,
                GeoJSON: 'readonly'
            }
        },
        rules: {
            'indent': ['error', 4],
            'quotes': ['error', 'single'],
            'semi': ['error', 'always'],
            'no-console': 'off',
            'no-undef': 'off',
        },
    },
]; 