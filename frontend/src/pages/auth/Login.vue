<script setup lang="ts">
import { ref } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useAuthStore } from '@/stores/auth';
import ApplyMateLogo from '@/components/branding/ApplyMateLogo.vue';

const router = useRouter();
const route = useRoute();
const auth = useAuthStore();

const form = ref({
    email: '',
    password: '',
});

const submitting = ref(false);
/** Field-level errors from the API (422 responses). */
const fieldErrors = ref<Record<string, string[]>>({});
/** Top-level message for unexpected failures (e.g. expired session, network). */
const formError = ref('');

async function submit(): Promise<void> {
    fieldErrors.value = {};
    formError.value = '';
    submitting.value = true;

    try {
        await auth.login({ ...form.value });

        await router.push(resolveDestination());
    } catch (error: unknown) {
        handleApiError(error);
    } finally {
        submitting.value = false;
    }
}

/**
 * One login page, role-based destination. A requested redirect is honoured
 * only when it is an internal route the authenticated user is allowed to use;
 * admin destinations never become reachable for regular users.
 */
function resolveDestination(): string | { name: string } {
    const isAdmin = auth.hasPermission('dashboard.admin.view');
    const requested = typeof route.query.redirect === 'string' ? route.query.redirect : null;

    // "/" is the generic entry redirect added by the guard. It is not an
    // explicit destination, so resolve it by role instead.
    if (requested && requested !== '/' && requested.startsWith('/') && !requested.startsWith('//')) {
        const resolved = router.resolve(requested);
        const needsAdmin = resolved.matched.some((record) => record.meta.requiresAdmin === true);
        if (resolved.name !== 'not-found' && (!needsAdmin || isAdmin)) {
            return requested;
        }
    }

    return { name: isAdmin ? 'admin-dashboard' : 'dashboard' };
}

function handleApiError(error: unknown): void {
    const response = (error as {
        response?: {
            status?: number;
            data?: { errors?: Record<string, string[]>; message?: string };
        };
    })?.response;

    if (response?.status === 422) {
        fieldErrors.value = response.data?.errors ?? {};
        return;
    }

    const noResponse = Boolean(
        (error as { request?: unknown; response?: unknown })?.request &&
            !(error as { response?: unknown })?.response,
    );
    formError.value = noResponse
        ? 'Cannot connect to the ApplyMate backend. Confirm the local runtime is running, then retry.'
        : (response?.data?.message ?? 'Unable to sign in right now. Please try again.');
}
</script>

<template>
    <div>
        <ApplyMateLogo :size="44" class="mb-6" />
        <h1 class="text-xl font-semibold tracking-tight text-slate-900">Welcome back</h1>
        <p class="mt-1 text-sm text-slate-500">Sign in to your ApplyMate account</p>

        <form class="mt-6 space-y-4" novalidate @submit.prevent="submit">
            <!-- Top-level error (session expired, network, server error) -->
            <p
                v-if="formError || auth.connectionError"
                class="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700"
                role="alert"
            >
                {{ formError || auth.connectionError }}
            </p>

            <div>
                <label for="login-email" class="block text-sm font-medium text-slate-700">Email</label>
                <input
                    id="login-email"
                    v-model="form.email"
                    type="email"
                    name="email"
                    autocomplete="email"
                    required
                    class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    :class="fieldErrors.email ? 'border-red-300' : ''"
                    :aria-invalid="fieldErrors.email ? 'true' : undefined"
                />
                <p v-if="fieldErrors.email" class="mt-1 text-xs text-red-600" role="alert">
                    {{ fieldErrors.email[0] }}
                </p>
            </div>

            <div>
                <label for="login-password" class="block text-sm font-medium text-slate-700">Password</label>
                <input
                    id="login-password"
                    v-model="form.password"
                    type="password"
                    name="password"
                    autocomplete="current-password"
                    required
                    class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    :class="fieldErrors.password ? 'border-red-300' : ''"
                    :aria-invalid="fieldErrors.password ? 'true' : undefined"
                />
                <p v-if="fieldErrors.password" class="mt-1 text-xs text-red-600" role="alert">
                    {{ fieldErrors.password[0] }}
                </p>
            </div>

            <button
                type="submit"
                :disabled="submitting"
                class="w-full rounded-lg bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500 focus-visible:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-60"
            >
                {{ submitting ? 'Signing in…' : 'Sign in' }}
            </button>
        </form>

        <p class="mt-6 text-center text-sm text-slate-500">
            Don't have an account?
            <router-link
                :to="{ name: 'register' }"
                class="font-medium text-emerald-600 hover:text-emerald-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500"
            >
                Create one
            </router-link>
        </p>
    </div>
</template>
