<script setup lang="ts">
import { ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { runtimeService, type RuntimeStatusResponse } from '@/services/runtime';

const status = ref<RuntimeStatusResponse | null>(null);
const loading = ref(false);
const error = ref('');
const actionMessage = ref('');

async function run(action: () => Promise<RuntimeStatusResponse>, label: string): Promise<void> {
    loading.value = true;
    error.value = '';
    actionMessage.value = '';
    try {
        const result = await action();
        status.value = result;
        if (result.ok) {
            actionMessage.value = `${label} completed.`;
        } else {
            error.value = `${label} failed: ${result.code}${result.message ? ` - ${result.message}` : ''}`;
        }
    } catch (err) {
        error.value = err instanceof Error ? err.message : `${label} failed.`;
    } finally {
        loading.value = false;
    }
}
</script>

<template>
    <div>
        <PageHeading
            title="Runtime status"
            description="Inspect and control the local Runtime Manager through the approved Tauri IPC commands."
        />

        <div class="mb-4 flex flex-wrap gap-2">
            <button class="rounded-lg bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="run(runtimeService.firstRunComplete, 'First-run setup')">First-run setup</button>
            <button class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="run(runtimeService.status, 'Status')">Status</button>
            <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="run(runtimeService.preflight, 'Preflight')">Preflight</button>
            <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="run(runtimeService.health, 'Health')">Health</button>
            <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="run(runtimeService.logs, 'Logs')">Logs</button>
            <button class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="run(runtimeService.start, 'Start')">Start</button>
            <button class="rounded-lg bg-rose-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="run(runtimeService.stop, 'Stop')">Stop</button>
        </div>

        <p v-if="actionMessage" class="mb-3 text-sm text-emerald-700">{{ actionMessage }}</p>
        <p v-if="error" class="mb-3 text-sm text-rose-700">{{ error }}</p>

        <pre v-if="status" class="overflow-auto rounded-xl border border-slate-200 bg-slate-50 p-4 text-xs text-slate-800">{{ JSON.stringify(status, null, 2) }}</pre>
    </div>
</template>
