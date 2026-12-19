<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { errorText, listSources, sourceSyncRuns, syncSource, type Source, type SyncRun } from '@/services/jobSources';

const sources = ref<Source[]>([]);
const sourceId = ref<number | null>(null);
const runs = ref<SyncRun[]>([]);
const error = ref('');
const message = ref('');
const loading = ref(false);

async function load(): Promise<void> {
    if (sourceId.value === null) return;
    loading.value = true;
    error.value = '';
    try {
        runs.value = await sourceSyncRuns(sourceId.value);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function runSync(): Promise<void> {
    if (sourceId.value === null) return;
    loading.value = true;
    error.value = '';
    try {
        const result = await syncSource(sourceId.value);
        message.value = String(result.reason ?? `Sync completed: ${JSON.stringify(result)}`);
        await load();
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
        <PageHeading title="Sync History" description="Paginated run logs with duration, fetched/created/deduped counts and errors." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <div class="mb-5 flex flex-wrap gap-3">
            <select v-model.number="sourceId" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option :value="null" disabled>Select a source</option>
                <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
            </select>
            <button type="button" :disabled="loading || sourceId === null" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm text-white disabled:opacity-50" @click="runSync">Run sync now</button>
        </div>

        <p v-if="loading" class="text-sm text-slate-500">Loading…</p>
        <div v-else class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                    <tr><th class="px-4 py-3">Run</th><th class="px-4 py-3">Status</th><th class="px-4 py-3">Fetched</th><th class="px-4 py-3">Created</th><th class="px-4 py-3">Deduped</th><th class="px-4 py-3">Duration</th><th class="px-4 py-3">Error</th></tr>
                </thead>
                <tbody class="divide-y divide-slate-100">
                    <tr v-for="run in runs" :key="run.id">
                        <td class="px-4 py-3">{{ run.id }}</td>
                        <td class="px-4 py-3">{{ run.status }}</td>
                        <td class="px-4 py-3">{{ run.items_fetched }}</td>
                        <td class="px-4 py-3">{{ run.items_created }}</td>
                        <td class="px-4 py-3">{{ run.items_deduped }}</td>
                        <td class="px-4 py-3">{{ run.duration_ms }} ms</td>
                        <td class="px-4 py-3 text-slate-500">{{ run.error_summary ?? '—' }}</td>
                    </tr>
                    <tr v-if="!runs.length"><td colspan="7" class="px-4 py-6 text-center text-slate-500">No runs recorded.</td></tr>
                </tbody>
            </table>
        </div>
    </div>
</template>
