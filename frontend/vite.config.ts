import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath, URL } from 'node:url';

const proxyTarget = process.env.VITE_API_PROXY_TARGET || 'http://127.0.0.1:8000';

export default defineConfig({
    plugins: [vue(), tailwindcss()],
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
});
