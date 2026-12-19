import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath, URL } from 'node:url';

const proxyTarget = process.env.VITE_API_PROXY_TARGET || 'http://127.0.0.1:8000';

export default defineConfig({
    base: '/build/',
    plugins: [
        vue(),
        tailwindcss(),
        {
            // Laravel keeps /build/ asset URLs. Tauri serves frontendDist at
            // the protocol root, so the emitted SPA entry document must use
            // relative asset URLs. The Vite manifest is left unchanged.
            name: 'applymate-tauri-index',
            apply: 'build',
            transformIndexHtml(html: string) {
                return html.replace(/(src|href)="\/build\//g, '$1="./');
            },
        },
    ],
    resolve: {
        alias: {
            '@': fileURLToPath(new URL('./src', import.meta.url)),
        },
    },
    server: {
        port: 5173,
        proxy: {
            '/sanctum': { target: proxyTarget, changeOrigin: true, credentials: true },
            '/api': { target: proxyTarget, changeOrigin: true, credentials: true },
            '/up': { target: proxyTarget, changeOrigin: true, credentials: true },
        },
    },
    build: {
        outDir: '../backend/public/build',
        emptyOutDir: true,
        manifest: 'manifest.json',
        sourcemap: false,
        rollupOptions: {
            input: [
                'index.html',
                'resources/js/app.js',
                'resources/css/app.css',
            ],
        },
    },
});
