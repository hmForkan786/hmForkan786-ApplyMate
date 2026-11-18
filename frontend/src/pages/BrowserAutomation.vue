<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';

const loading = ref(true);
const submitting = ref(false);
const error = ref('');
const workerStatus = ref('unknown');
const workerVersion = ref('');
const tasks = ref<any[]>([]);
const url = ref('');
const statusFilter = ref('');

async function checkHealth(): Promise<void> {
    try {
        const { data } = await api.get('/browser-tasks/health');
        workerStatus.value = data.worker ?? 'unknown';
        workerVersion.value = data.version ?? '';
    } catch {
        workerStatus.value = 'offline';
    }
}

async function load(): Promise<void> {
    loading.value = true;
    try {
        const { data } = await api.get('/browser-tasks');
        tasks.value = data.tasks ?? [];
    } catch {
        error.value = 'Failed to load tasks.';
    } finally {
        loading.value = false;
    }
}

async function submit(): Promise<void> {
    if (!url.value) return;
    submitting.value = true;
    error.value = '';
    try {
        await api.post('/browser-tasks', { url: url.value });
        url.value = '';
        await load();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        error.value = resp?.data?.message ?? 'Failed to submit task.';
    } finally {
        submitting.value = false;
    }
}

async function retry(id: number): Promise<void> {
    try {
        await api.post(`/browser-tasks/${id}/retry`);
        await load();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        error.value = resp?.data?.message ?? 'Retry failed.';
    }
}

const filteredTasks = computed(() =>
    statusFilter.value ? tasks.value.filter((t) => t.status === statusFilter.value) : tasks.value
);

onMounted(async () => {
    await checkHealth();
    await load();
});
</script>

<template>
    <div>
        <PageHeading title="Browser Automation" description="Extract public job details via the browser worker (no auto-submission)." />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <div class="flex items-center justify-between">
                <h2 class="text-base font-semibold text-slate-900">Worker status</h2>
                <span class="text-sm" :class="workerStatus === 'online' ? 'text-emerald-600' : 'text-red-600'">
                    {{ workerStatus }} <span v-if="workerVersion" class="text-slate-400">v{{ workerVersion }}</span>
                </span>
            </div>
            <div class="mt-4 flex gap-2">
                <input v-model="url" type="url" placeholder="https://example.com/job" class="block flex-1 rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                <button
                    type="button"
                    :disabled="submitting"
                    class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 hover:bg-emerald-400 disabled:opacity-60"
                    @click="submit"
                >
                    {{ submitting ? 'Submitting…' : 'Extract' }}
                </button>
            </div>
        </section>

        <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <div class="flex items-center justify-between">
                <h2 class="text-base font-semibold text-slate-900">Task history</h2>
                <select v-model="statusFilter" class="rounded-lg border-slate-300 text-xs shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">All</option>
                    <option value="queued">Queued</option>
                    <option value="running">Running</option>
                    <option value="completed">Completed</option>
                    <option value="failed">Failed</option>
                    <option value="needs_user_action">Needs action</option>
                </select>
            </div>
            <div v-if="loading" class="mt-3 text-sm text-slate-500">Loading…</div>
            <ul v-else class="mt-3 divide-y divide-slate-100">
                <li v-for="t in filteredTasks" :key="t.id" class="py-3">
                    <p class="text-sm font-medium text-slate-900">{{ t.url }}</p>
                    <p class="text-xs text-slate-500">
                        Status: {{ t.status }}
                        <span v-if="t.duration_ms"> · {{ t.duration_ms }}ms</span>
                        <span v-if="t.retry_count"> · retries: {{ t.retry_count }}</span>
                    </p>
                    <p v-if="t.result?.title" class="text-xs text-slate-600">Title: {{ t.result.title }}</p>
                    <p v-if="t.error" class="text-xs text-red-600">{{ t.error }} ({{ t.error_category }})</p>
                    <button
                        v-if="t.status === 'failed'"
                        type="button"
                        class="mt-1 text-xs text-indigo-600 hover:text-indigo-800"
                        @click="retry(t.id)"
                    >
                        Retry
                    </button>
                </li>
                <li v-if="filteredTasks.length === 0" class="py-3 text-sm text-slate-400">No tasks.</li>
            </ul>
        </section>
    </div>
</template>
