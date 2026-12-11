import { defineStore } from 'pinia';
import { ref, computed } from 'vue';
import type { User } from '@/types/auth';
import {
    fetchCurrentUser,
    login as apiLogin,
    logout as apiLogout,
    register as apiRegister,
} from '@/services/auth';
import { releaseDashboardLease, startDashboardLease } from '@/services/runtimeLease';

export const useAuthStore = defineStore('auth', () => {
    const user = ref<User | null>(null);
    const loading = ref(false);
    /** True once the current session has been resolved from the backend. */
    const initialized = ref(false);

    const isAuthenticated = computed(() => user.value !== null);

    /** Restore authentication state once per page load. */
    async function init(): Promise<void> {
        if (initialized.value) {
            return;
        }

        initialized.value = true;
        await fetchUser();
    }

    async function register(payload: {
        name: string;
        email: string;
        password: string;
        password_confirmation: string;
    }): Promise<User> {
        const response = await apiRegister(payload);
        user.value = response.user;
        void startDashboardLease();
        return response.user;
    }

    async function login(payload: {
        email: string;
        password: string;
    }): Promise<User> {
        const response = await apiLogin(payload);
        user.value = response.user;
        void startDashboardLease();
        return response.user;
    }

    async function logout(): Promise<void> {
        await releaseDashboardLease();
        await apiLogout();
        user.value = null;
    }

    async function fetchUser(): Promise<void> {
        loading.value = true;
        try {
            user.value = await fetchCurrentUser();
            if (user.value) {
                void startDashboardLease();
            }
        } catch {
            // 401 or network failure: treat as guest.
            user.value = null;
        } finally {
            loading.value = false;
        }
    }

    function setUser(next: User | null): void {
        user.value = next;
        if (next === null) {
            void releaseDashboardLease();
        }
    }

    return {
        user,
        loading,
        initialized,
        isAuthenticated,
        init,
        register,
        login,
        logout,
        fetchUser,
        setUser,
    };
});
