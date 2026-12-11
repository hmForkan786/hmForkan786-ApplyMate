<script setup lang="ts">
import { onErrorCaptured, ref } from 'vue';
import { logger } from '@/services/logger';

/**
 * Vue error boundary: a rendering failure in one page shows a recoverable
 * fallback instead of a blank app. The error is reported through the
 * central logger; `return false` stops propagation to the global handler.
 */
const captured = ref<Error | null>(null);

onErrorCaptured((err) => {
    const error = err instanceof Error ? err : new Error(String(err));
    captured.value = error;
    logger.error('Component error captured by AppErrorBoundary', {
        error: error.message,
    });
    return false;
});

function reloadPage(): void {
    window.location.reload();
}

function goHome(): void {
    captured.value = null;
    window.location.href = '/';
}
</script>

<template>
    <div
        v-if="captured"
        role="alert"
        class="flex min-h-screen flex-col items-center justify-center gap-4 bg-slate-50 px-6 text-center"
    >
        <h1 class="text-xl font-semibold text-slate-900">Something went wrong</h1>
        <p class="max-w-md text-sm text-slate-600">
            This page hit an unexpected error. Your saved data is unaffected — try reloading,
            or return to the dashboard.
        </p>
        <p v-if="captured.message" class="max-w-md break-words text-xs text-rose-700">
            {{ captured.message }}
        </p>
        <div class="flex gap-3">
            <button
                type="button"
                class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-500"
                @click="reloadPage"
            >
                Reload page
            </button>
            <button
                type="button"
                class="rounded-lg border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-800 hover:bg-slate-100"
                @click="goHome"
            >
                Go to dashboard
            </button>
        </div>
    </div>
    <slot v-else />
</template>
