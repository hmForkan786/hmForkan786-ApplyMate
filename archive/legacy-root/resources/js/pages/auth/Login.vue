<script setup lang="ts">
import { ref } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useAuthStore } from '@/stores/auth';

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

        const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : null;
        await router.push(redirect ?? { name: 'dashboard' });
    } catch (error: unknown) {
        handleApiError(error);
    } finally {
        submitting.value = false;
    }
}

function handleApiError(error: unknown): void {
    const status = (error as { response?: { status?: number; data?: { errors?: Record<string, string[]> } } })
        ?.response?.status;

    if (status === 422) {
        fieldErrors.value =
            (error as { response: { data: { errors: Record<string, string[]> } } }).response.data.errors ?? {};
        return;
    }

    formError.value = 'Unable to sign in right now. Please try again.';
}
</script>

<template>
    <div>
        <h1 class="text-xl font-semibold tracking-tight text-slate-900">Welcome back</h1>
        <p class="mt-1 text-sm text-slate-500">Sign in to your ApplyMate account</p>

        <form class="mt-6 space-y-4" novalidate @submit.prevent="submit">
            <!-- Top-level error (session expired, network, server error) -->
            <p
                v-if="formError"
                class="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700"
                role="alert"
            >
                {{ formError }}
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
