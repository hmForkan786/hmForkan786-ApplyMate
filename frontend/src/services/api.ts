import axios, { AxiosError, type AxiosInstance } from 'axios';
import router from '@/router';

/**
 * Reusable API client for the versioned ApplyMate API.
 *
 * The Laravel backend serves the frontend on the same origin, so a
 * relative base URL keeps development (Vite dev server proxy-less
 * same-host usage) and production identical without CORS setup.
 */
const API_ROOT = (import.meta.env.VITE_API_URL as string | undefined) ?? '';

const api: AxiosInstance = axios.create({
    baseURL: `${API_ROOT}/api/v1`,
    timeout: 10_000,
    withCredentials: true,
    headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
    },
});

/**
 * Central response error handling.
 *
 * A 401 while on a protected page means the session expired or was
 * invalidated server-side: the local auth state is cleared and the
 * user is redirected to the login page, preserving the intended
 * destination. Other errors are normalized and re-thrown so callers
 * can react explicitly.
 */
api.interceptors.response.use(
    (response) => response,
    async (error: AxiosError) => {
        if (error.response) {
            const status = error.response.status;
            console.error(
                `[api] ${error.config?.method?.toUpperCase()} ${error.config?.url} failed with status ${status}`,
            );

            if (status === 401 || status === 419) {
                const { useAuthStore } = await import('@/stores/auth');
                const auth = useAuthStore();
                auth.setUser(null);

                const currentRoute = router.currentRoute.value;
                if (currentRoute.meta.requiresAuth && currentRoute.name !== 'login') {
                    await router.push({
                        name: 'login',
                        query: { redirect: currentRoute.fullPath },
                    });
                }
            }
        } else if (error.request) {
            // Request was made but no response was received.
            console.error(`[api] ${error.config?.url} received no response:`, error.message);
        } else {
            console.error('[api] Request setup failed:', error.message);
        }

        return Promise.reject(error);
    },
);

export default api;
