import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { User } from '@/types/auth';
import {
    fetchCurrentUser,
    login as apiLogin,
    logout as apiLogout,
    register as apiRegister,
} from '@/services/auth';
import { suppressAuthRedirect } from '@/services/api';
import { releaseDashboardLease, startDashboardLease } from '@/services/runtimeLease';

export const useAuthStore = defineStore('auth', () => {
    const user = ref<User | null>(null);
    const loading = ref(false);
    /** True once the current session has been resolved from the backend. */
    const initialized = ref(false);
    /** Connection/backend error shown on the login form, never a secret. */
    const connectionError = ref('');

    const isAuthenticated = computed(() => user.value !== null);
    const isSuperAdmin = computed(() => user.value?.is_super_admin === true);

    const isLegacyAdmin = computed(
        () => user.value?.is_admin === true && (user.value?.role_names?.length ?? 0) === 0,
    );
    const isAdmin = computed(
        () => isSuperAdmin.value
            || user.value?.role_names?.includes('admin') === true
            || isLegacyAdmin.value,
    );

    /** Authoritative check: permissions come from the backend /auth/me payload. */
    function hasPermission(permission: string): boolean {
        if (!user.value) return false;
        if (isSuperAdmin.value || isLegacyAdmin.value) return true;
        return user.value.permission_names?.includes(permission) ?? false;
    }

    /** Restore authentication state once per page load. */
    async function init(): Promise<void> {
        if (initialized.value || loading.value) {
            return;
        }

        // The router guard owns redirects. Suppress interceptor redirects while
        // restoring so a 401 cannot cancel the first navigation or a later
        // Dashboard navigation after login.
        suppressAuthRedirect(true);
        try {
            await fetchUser();
            initialized.value = true;
        } finally {
            suppressAuthRedirect(false);
        }
    }

    async function register(payload: {
        name: string;
        email: string;
        password: string;
        password_confirmation: string;
    }): Promise<User> {
        const response = await apiRegister(payload);
        user.value = response.user;
        initialized.value = true;
        connectionError.value = '';
        void startDashboardLease();
        return response.user;
    }

    async function login(payload: {
        email: string;
        password: string;
    }): Promise<User> {
        await apiLogin(payload);
        // Confirm the session with the authoritative backend endpoint before
        // declaring success. A stale/replaced session must leave the user on
        // the login form instead of a protected page.
        const current = await fetchCurrentUser();
        if (!current) {
            throw new Error('Session verification failed');
        }
        user.value = current;
        initialized.value = true;
        connectionError.value = '';
        void startDashboardLease();
        return current;
    }

    async function logout(): Promise<void> {
        await releaseDashboardLease();
        await apiLogout();
        user.value = null;
        initialized.value = true;
        connectionError.value = '';
    }

    async function fetchUser(): Promise<void> {
        loading.value = true;
        connectionError.value = '';
        try {
            user.value = await fetchCurrentUser();
            if (user.value) {
                void startDashboardLease();
            }
        } catch (error: unknown) {
            user.value = null;
            const status = (error as { response?: { status?: number } })?.response?.status;
            if (status === 401 || status === 419) {
                // Invalid or expired session: clean guest state, no connection error.
                return;
            }
            connectionError.value =
                'Cannot connect to the ApplyMate backend. Confirm the local runtime is running, then retry.';
            throw error;
        } finally {
            loading.value = false;
        }
    }

    function setUser(next: User | null): void {
        if (next === null && user.value === null) {
            // Already a guest. Releasing again would issue another failing
            // authenticated request and repeat the 401/419 loop.
            initialized.value = true;
            return;
        }
        user.value = next;
        if (next === null) {
            initialized.value = true;
            void releaseDashboardLease();
        }
    }

    return {
        user,
        loading,
        initialized,
        connectionError,
        isAuthenticated,
        isSuperAdmin,
        isAdmin,
        hasPermission,
        init,
        register,
        login,
        logout,
        fetchUser,
        setUser,
    };
});
