import './bootstrap.ts';

import { createApp } from 'vue';
import { createPinia } from 'pinia';

import App from './App.vue';
import router from './router';
import { logger } from './services/logger';

import './assets/app.css';
import './assets/brand.css';

const app = createApp(App);
app.use(createPinia());
app.use(router);

// Global failure visibility: Vue errors, uncaught runtime errors and
// unhandled promise rejections all land in the central logger (console
// + persistent Tauri client log) instead of vanishing silently.
app.config.errorHandler = (err, _instance, info) => {
    logger.error('Unhandled Vue error', {
        error: err instanceof Error ? err.message : String(err),
        info: String(info),
    });
};

window.addEventListener('error', (event) => {
    logger.error('Unhandled window error', {
        message: event.message,
        source: event.filename,
        line: event.lineno,
        column: event.colno,
    });
});

window.addEventListener('unhandledrejection', (event) => {
    logger.error('Unhandled promise rejection', {
        reason: event.reason instanceof Error ? event.reason.message : String(event.reason),
    });
});

app.mount('#app');
