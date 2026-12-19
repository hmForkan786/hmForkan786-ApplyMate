<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { errorText, listSources, sourceHealthChecks, type HealthCheck, type Source } from '@/services/jobSources';

const sources = ref<Source[]>([]);
const sourceId = ref<number | null>(null);
const checks = ref<HealthCheck[]>([]);
const error = ref('');
const loading = ref(false);

const averageLatency = computed(() => {
    if (!checks.value.length) return 0;
    return Math.round(checks.value.reduce((sum, item) => sum + item.latency_ms, 0) / checks.value.length);
});
const failureRate = computed(() => {
    if (!checks.value.length) return '0%';
    const failed = checks.value.filter((item) => item.error || !item.normalization_ok).length;
    return `${Math.round((failed / checks.value.length) * 100)}%`;
});

async function load(): Promise<void> {
    if (sourceId.value === null) return;
    loading.value = true;
    error.value = '';
    try {
        checks.value = await sourceHealthChecks(sourceId.value);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

watch(sourceId, load);
onMounted(async () => {
    try {
        sources.value = await listSources();
        if (sources.value.length) sourceId.value = sources.value[0].id;
    } catch (err) {
        error.value = errorText(err);
    }
});
</script>

<template>
    <div>
        <PageHeading title="Source Health" description="Failure rates, latency, robots/HTTP alerts from recorded dry-runs." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <div class="mb-5 flex flex-wrap gap-3">
            <select v-model.number="sourceId" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option :value="null" disabled>Select a source</option>
                <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
            </select>
            <span class="rounded-full bg-slate-100 px-3 py-2 text-sm text-slate-700">Avg latency: {{ averageLatency }} ms</span>
            <span class="rounded-full bg-slate-100 px-3 py-2 text-sm text-slate-700">Failure rate: {{ failureRate }}</span>
        </div>

        <div v-if="loading" class="text-sm text-slate-500">Loading…</div>
        <div v-else class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                    <tr><th class="px-4 py-3">Checked</th><th class="px-4 py-3">HTTP</th><th class="px-4 py-3">Final URL</th><th class="px-4 py-3">Latency</th><th class="px-4 py-3">Samples</th><th class="px-4 py-3">Normalized</th><th class="px-4 py-3">Duplicates</th><th class="px-4 py-3">Error</th></tr>
                </thead>
                <tbody class="divide-y divide-slate-100">
                    <tr v-for="check in checks" :key="check.id">
                        <td class="px-4 py-3">{{ new Date(check.created_at).toLocaleString() }}</td>
                        <td class="px-4 py-3">{{ check.http_status ?? '—' }}</td>
                        <td class="max-w-xs truncate px-4 py-3">{{ check.final_url ?? '—' }}</td>
                        <td class="px-4 py-3">{{ check.latency_ms }} ms</td>
                        <td class="px-4 py-3">{{ check.sample_count }}</td>
                        <td class="px-4 py-3">{{ check.normalization_ok ? 'pass' : 'fail' }}</td>
                        <td class="px-4 py-3">{{ check.duplicate_count }}</td>
                        <td class="px-4 py-3 text-slate-500">{{ check.error ?? '—' }}</td>
                    </tr>
                    <tr v-if="!checks.length"><td colspan="8" class="px-4 py-6 text-center text-slate-500">No health checks recorded.</td></tr>
                </tbody>
            </table>
        </div>
    </div>
</template>
