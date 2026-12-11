import js from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';
import pluginVue from 'eslint-plugin-vue';

/**
 * Flat ESLint config for the Vue 3 + TypeScript SPA.
 * Scope: src/ and tests/ (run via `npm run lint` from frontend/).
 */
export default tseslint.config(
    { ignores: ['dist/**', 'node_modules/**', 'coverage/**'] },
    js.configs.recommended,
    ...tseslint.configs.recommended,
    ...pluginVue.configs['flat/essential'],
    {
        files: ['**/*.js'],
        languageOptions: {
            globals: {
                ...globals.browser,
                ...globals.node,
            },
        },
    },
    {
        files: ['**/*.{ts,mts,tsx,vue}'],
        languageOptions: {
            globals: {
                ...globals.browser,
                ...globals.node,
            },
            parserOptions: {
                parser: tseslint.parser,
                ecmaVersion: 'latest',
                sourceType: 'module',
            },
        },
        rules: {
            // Single-word page/component names (Login.vue, Jobs.vue, ...)
            // are this app's established convention.
            'vue/multi-word-component-names': 'off',
            // Underscore-prefixed identifiers mark intentionally unused
            // parameters (e.g. event handlers that ignore their argument).
            '@typescript-eslint/no-unused-vars': [
                'error',
                { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
            ],
            // Baseline (2026-12-11): 46 pre-existing `any` usages in the
            // service/type layers. Downgraded to warn (visible in CI) rather
            // than hidden — tighten back to 'error' as types are added.
            '@typescript-eslint/no-explicit-any': 'warn',
        },
    },
);
