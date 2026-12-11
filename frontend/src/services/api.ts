import axios, { AxiosError, type AxiosInstance, type InternalAxiosRequestConfig } from 'axios';
import router from '@/router';
import { API_V1_ROOT } from '@/config/api';
import { logger } from './logger';

/**
 * Reusable API client for the versioned ApplyMate API.
 *
 * The base origin comes from the centralized environment contract. Same-origin
 * hosting and the local Vite proxy leave VITE_API_URL empty; split-origin and
 * Tauri builds set it explicitly. No business logic contains a domain or port.
 */
const api: AxiosInstance = axios.create({
    baseURL: API_V1_ROOT,
    timeout: 60_000,
    withCredentials: true,
    headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json',
    },
});

/**
 * The router guard is the single authority for login redirects. During session
 * restoration the interceptor must only clear stale user state; pushing login
 * from both places creates competing navigations that can cancel the post-login
 * Dashboard navigation.
 */
let authRedirectSuppressed = false;

export function suppressAuthRedirect(suppressed: boolean): void {
    authRedirectSuppressed = suppressed;
}

/** Waits for the managed backend before authentication state is resolved. */
export async function waitForBackend(retries = 10, delayMs = 500): Promise<void> {
    for (let attempt = 0; attempt < retries; attempt += 1) {
        try {
            await api.get('/health');
            return;
        } catch {
            if (attempt + 1 < retries) {
                await new Promise((resolve) => setTimeout(resolve, delayMs));
            }
        }
    }
    throw new Error('ApplyMate backend is not ready');
}

/**
 * Central response error handling.
 *
 * A 401 while on a protected page means the session expired or was
 * invalidated server-side: the local auth state is cleared and the
 * user is redirected to the login page, preserving the intended
 * destination. Other errors are normalized and re-thrown so callers
 * can react explicitly.
 */
type RetryableConfig = InternalAxiosRequestConfig & { _retryCount?: number };

const MAX_GET_RETRIES = 2;

api.interceptors.response.use(
    (response) => response,
    async (error: AxiosError) => {
        // Bounded retry for idempotent GETs only: transient network
        // failures (no response) and bad-gateway statuses get up to two
        // exponential-backoff retries. Mutations are never retried here —
        // a blind POST replay could duplicate server-side effects.
        const retryConfig = error.config as RetryableConfig | undefined;
        const method = (retryConfig?.method ?? 'get').toLowerCase();
        const status = error.response?.status;
        const retryable =
            method === 'get' &&
            (!error.response || status === 502 || status === 503 || status === 504);
        if (retryConfig && retryable && (retryConfig._retryCount ?? 0) < MAX_GET_RETRIES) {
            retryConfig._retryCount = (retryConfig._retryCount ?? 0) + 1;
            const backoffMs = 250 * 2 ** (retryConfig._retryCount - 1) + Math.floor(Math.random() * 100);
            logger.warn('Retrying GET after transient failure', {
                url: retryConfig.url,
                attempt: retryConfig._retryCount,
                status: status ?? 'network',
            });
            await new Promise((resolve) => setTimeout(resolve, backoffMs));
            return api.request(retryConfig);
        }

        if (error.response) {
            logger.error(
                `[api] ${error.config?.method?.toUpperCase()} ${error.config?.url} failed with status ${status}`,
            );

            if (status === 401 || status === 419) {
                // Dashboard lease calls are best-effort background traffic. A
                // failure there must not clear the session: doing so makes the
                // release/unknown calls re-enter this interceptor and creates a
                // request loop whose fresh session cookies overwrite the
                // authenticated one.
                const url = error.config?.url ?? '';
                if (url.includes('/runtime/session/')) {
                    return Promise.reject(error);
                }

                const { useAuthStore } = await import('@/stores/auth');
                const auth = useAuthStore();
                auth.setUser(null);

                const currentRoute = router.currentRoute.value;
                if (
                    !authRedirectSuppressed &&
                    currentRoute.meta.requiresAuth &&
                    currentRoute.name !== 'login'
                ) {
                    await router.push({
                        name: 'login',
                        query: { redirect: currentRoute.fullPath },
                    });
                }
            }
        } else if (error.request) {
            // Request was made but no response was received.
            logger.error(`[api] ${error.config?.url} received no response`, { error: error.message });
        } else {
            logger.error('[api] Request setup failed', { error: error.message });
        }

        return Promise.reject(error);
    },
);

export default api;
