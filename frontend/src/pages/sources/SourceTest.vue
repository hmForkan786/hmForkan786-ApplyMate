<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { errorText, listSources, testConnection, type Source, type TestResult } from '@/services/jobSources';

const sources = ref<Source[]>([]);
const sourceId = ref<number | null>(null);
const method = ref('RSS_XML');
const specText = ref(JSON.stringify({ feed_url: 'https://example.com/jobs/feed' }, null, 2));
const result = ref<TestResult | null>(null);
const loading = ref(false);
const error = ref('');

async function load(): Promise<void> {
    try {
        sources.value = await listSources();
        if (sources.value.length) sourceId.value = sources.value[0].id;
    } catch (err) {
        error.value = errorText(err);
    }
}

async function run(): Promise<void> {
    if (sourceId.value === null) {
        error.value = 'Select a source first.';
        return;
    }
    loading.value = true;
    error.value = '';
    result.value = null;
    try {
        let spec: Record<string, unknown> = {};
        try {
            spec = JSON.parse(specText.value) as Record<string, unknown>;
        } catch {
            throw new Error('Spec must be a valid JSON object.');
        }
        result.value = await testConnection(sourceId.value, { integration_method: method.value, spec });
    } catch (err) {
        error.value = err instanceof Error ? err.message : errorText(err);
    } finally {
        loading.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Test Connection" description="Bounded dry-run: at most one page and ten items. No schedule is activated." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <form class="space-y-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm" @submit.prevent="run">
            <label class="block text-sm font-medium text-slate-700">Source
                <select v-model.number="sourceId" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                    <option :value="null" disabled>Select a source</option>
                    <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
                </select>
            </label>
            <label class="block text-sm font-medium text-slate-700">Method
                <select v-model="method" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                    <option value="OFFICIAL_API">Official API</option><option value="RSS_XML">RSS / XML</option>
                    <option value="APPROVED_HTML">Approved HTML</option><option value="USER_JOB_URL">Single job URL</option>
                </select>
            </label>
            <label class="block text-sm font-medium text-slate-700">Spec (JSON)
                <textarea v-model="specText" rows="8" class="mt-2 w-full rounded-lg border border-slate-300 p-3 font-mono text-xs"></textarea>
            </label>
            <button type="submit" :disabled="loading || sourceId === null" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50">Run dry-run</button>
        </form>

        <div v-if="result" class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <h2 class="text-base font-semibold text-slate-900">Diagnostics</h2>
            <dl class="mt-4 grid gap-3 text-sm sm:grid-cols-2">
                <div><dt class="text-slate-500">Outcome</dt><dd class="font-medium">{{ result.ok ? 'passed' : 'failed' }}</dd></div>
                <div><dt class="text-slate-500">Reason</dt><dd>{{ result.reason ?? result.message ?? '—' }}</dd></div>
                <div><dt class="text-slate-500">HTTP status</dt><dd>{{ result.http_status ?? '—' }}</dd></div>
                <div><dt class="text-slate-500">Final URL</dt><dd class="break-all">{{ result.final_url ?? '—' }}</dd></div>
                <div><dt class="text-slate-500">Latency</dt><dd>{{ result.latency_ms ?? 0 }} ms</dd></div>
                <div><dt class="text-slate-500">Integration method</dt><dd>{{ result.integration_method ?? '—' }}</dd></div>
                <div><dt class="text-slate-500">Sample extracted</dt><dd>{{ result.sample_count ?? 0 }}</dd></div>
                <div><dt class="text-slate-500">Normalization</dt><dd>{{ result.normalization_ok ? 'pass' : 'fail' }}</dd></div>
                <div><dt class="text-slate-500">Duplicates</dt><dd>{{ result.duplicate_count ?? 0 }}</dd></div>
            </dl>
        </div>
    </div>
</template>
