<script setup lang="ts">
import { ref } from 'vue';
import { useRouter } from 'vue-router';
import { useAuthStore } from '@/stores/auth';

const router = useRouter();
const auth = useAuthStore();

const form = ref({
    name: '',
    email: '',
    password: '',
    password_confirmation: '',
});

const submitting = ref(false);
/** Field-level errors from the API (422 responses). */
const fieldErrors = ref<Record<string, string[]>>({});
/** Top-level message for unexpected failures (e.g. network, server error). */
const formError = ref('');

async function submit(): Promise<void> {
    fieldErrors.value = {};
    formError.value = '';
    submitting.value = true;

    try {
        await auth.register({ ...form.value });
        await router.push({ name: 'dashboard' });
    } catch (error: unknown) {
        handleApiError(error);
    } finally {
        submitting.value = false;
    }
}

function handleApiError(error: unknown): void {
    const response = (error as { response?: { status?: number; data?: { errors?: Record<string, string[]> } } })
        ?.response;

    if (response?.status === 422) {
        fieldErrors.value = response.data?.errors ?? {};
        return;
    }

    formError.value = 'Unable to create your account right now. Please try again.';
}
</script>

<template>
    <div>
        <h1 class="text-xl font-semibold tracking-tight text-slate-900">Create your account</h1>
        <p class="mt-1 text-sm text-slate-500">Start organizing your job search with ApplyMate</p>

        <form class="mt-6 space-y-4" novalidate @submit.prevent="submit">
            <!-- Top-level error (network, server error) -->
            <p
                v-if="formError"
                class="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700"
                role="alert"
            >
                {{ formError }}
            </p>

            <div>
                <label for="register-name" class="block text-sm font-medium text-slate-700">Name</label>
                <input
                    id="register-name"
                    v-model="form.name"
                    type="text"
                    name="name"
                    autocomplete="name"
                    required
                    class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    :class="fieldErrors.name ? 'border-red-300' : ''"
                    :aria-invalid="fieldErrors.name ? 'true' : undefined"
                />
                <p v-if="fieldErrors.name" class="mt-1 text-xs text-red-600" role="alert">
                    {{ fieldErrors.name[0] }}
                </p>
            </div>

            <div>
                <label for="register-email" class="block text-sm font-medium text-slate-700">Email</label>
                <input
                    id="register-email"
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
                <label for="register-password" class="block text-sm font-medium text-slate-700">Password</label>
                <input
                    id="register-password"
                    v-model="form.password"
                    type="password"
                    name="password"
                    autocomplete="new-password"
                    required
                    minlength="12"
                    class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    :class="fieldErrors.password ? 'border-red-300' : ''"
                    :aria-invalid="fieldErrors.password ? 'true' : undefined"
                />
                <p v-if="fieldErrors.password" class="mt-1 text-xs text-red-600" role="alert">
                    {{ fieldErrors.password[0] }}
                </p>
                <p v-else class="mt-1 text-xs text-slate-400">At least 12 characters with upper and lower case, a number and a symbol.</p>
            </div>

            <div>
                <label for="register-password-confirmation" class="block text-sm font-medium text-slate-700">
                    Confirm password
                </label>
                <input
                    id="register-password-confirmation"
                    v-model="form.password_confirmation"
                    type="password"
                    name="password_confirmation"
                    autocomplete="new-password"
                    required
                    class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    :class="fieldErrors.password_confirmation ? 'border-red-300' : ''"
                    :aria-invalid="fieldErrors.password_confirmation ? 'true' : undefined"
                />
                <p
                    v-if="fieldErrors.password_confirmation"
                    class="mt-1 text-xs text-red-600"
                    role="alert"
                >
                    {{ fieldErrors.password_confirmation[0] }}
                </p>
            </div>

            <button
                type="submit"
                :disabled="submitting"
                class="w-full rounded-lg bg-emerald-500 px-4 py-2.5 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500 focus-visible:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-60"
            >
                {{ submitting ? 'Creating account…' : 'Create account' }}
            </button>
        </form>

        <p class="mt-6 text-center text-sm text-slate-500">
            Already have an account?
            <router-link
                :to="{ name: 'login' }"
                class="font-medium text-emerald-600 hover:text-emerald-500 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500"
            >
                Sign in
            </router-link>
        </p>
    </div>
</template>
