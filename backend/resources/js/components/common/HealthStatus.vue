<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { checkHealth, type HealthResponse } from '@/services/health';

type HealthState = 'loading' | 'connected' | 'unavailable';

const state = ref<HealthState>('loading');
const health = ref<HealthResponse | null>(null);

async function load(): Promise<void> {
    state.value = 'loading';
    try {
        const { data } = await checkHealth();
        health.value = data;
        state.value = 'connected';
    } catch {
        health.value = null;
        state.value = 'unavailable';
    }
}

function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    return Number.isNaN(parsed.getTime()) ? iso : parsed.toLocaleString();
}

onMounted(load);

defineExpose({ load });
</script>

<template>
    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
        <div class="flex items-center justify-between gap-4">
            <h2 class="text-sm font-medium text-slate-500">Backend status</h2>

            <span v-if="state === 'connected'" class="inline-flex items-center gap-2 rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200">
                <span class="h-2 w-2 rounded-full bg-emerald-500" aria-hidden="true"></span>
                Connected
            </span>

            <span v-else-if="state === 'loading'" class="inline-flex items-center gap-2 rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-600 ring-1 ring-inset ring-slate-200">
                <span class="h-2 w-2 animate-pulse rounded-full bg-slate-400" aria-hidden="true"></span>
                Checking&hellip;
            </span>

            <span v-else class="inline-flex items-center gap-2 rounded-full bg-red-50 px-2.5 py-1 text-xs font-medium text-red-700 ring-1 ring-inset ring-red-200">
                <span class="h-2 w-2 rounded-full bg-red-500" aria-hidden="true"></span>
                Unavailable
            </span>
        </div>

        <div v-if="state === 'connected' && health" class="mt-3 text-sm text-slate-600">
            <p>
                <span class="font-medium text-slate-900">{{ health.app }}</span>
                is healthy &middot; API v{{ health.version }}
            </p>
            <p class="mt-1 text-xs text-slate-500">Last checked: {{ formatTimestamp(health.timestamp) }}</p>
        </div>

        <p v-else-if="state === 'loading'" class="mt-3 text-sm text-slate-500">
            Contacting the ApplyMate API&hellip;
        </p>

        <div v-else class="mt-3 text-sm text-slate-600">
            <p>The API could not be reached. Please make sure the Laravel server is running.</p>
            <button
                type="button"
                class="mt-3 rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-slate-400"
                @click="load"
            >
                Retry
            </button>
        </div>
    </div>
</template>
