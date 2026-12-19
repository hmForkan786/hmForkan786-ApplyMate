<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import StatCard from '@/components/common/StatCard.vue';
import { dashboard, errorText, type SyncRun } from '@/services/jobSources';

const loading = ref(true);
const error = ref('');
const stats = ref<Record<string, unknown>>({});

const links = [
    { to: '/job-source-library/library', label: 'Source Library', hint: 'Search and manage every source' },
    { to: '/job-source-library/import', label: 'Import Excel / CSV', hint: 'Preview before persisting' },
    { to: '/job-source-library/discover', label: 'Discover with AI', hint: 'Evidence-backed search results' },
    { to: '/job-source-library/add', label: 'Add Website', hint: 'Manual validated entry' },
    { to: '/job-source-library/test', label: 'Test Connection', hint: 'Bounded dry-run diagnostics' },
    { to: '/job-source-library/sync-history', label: 'Sync History', hint: 'Run logs and error summaries' },
    { to: '/job-source-library/health', label: 'Source Health', hint: 'Latency and failure trends' },
    { to: '/job-source-library/adapters', label: 'Adapter Management', hint: 'Versioned specs and approvals' },
];

function value(key: string): string {
    return String(stats.value[key] ?? 0);
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        stats.value = await dashboard();
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Job Source Dashboard" description="Live counts from your own source library. No hardcoded metrics." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="loading" class="text-sm text-slate-500">Loading…</p>
        <div v-else>
            <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <StatCard title="Total sources" :value="value('total_sources')" />
                <StatCard title="Connected" :value="value('connected')" />
                <StatCard title="Pending review" :value="value('pending_review')" />
                <StatCard title="Failed" :value="value('failed')" />
                <StatCard title="Active syncs" :value="value('active_syncs')" />
                <StatCard title="Discovered jobs" :value="value('discovered_jobs')" />
            </div>

            <section class="mt-8 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Manage sources</h2>
                <div class="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                    <router-link v-for="link in links" :key="link.to" :to="link.to"
                        class="rounded-lg border border-slate-200 p-4 transition hover:border-emerald-300 hover:bg-emerald-50">
                        <span class="block text-sm font-medium text-slate-800">{{ link.label }}</span>
                        <span class="mt-1 block text-xs text-slate-500">{{ link.hint }}</span>
                    </router-link>
                </div>
            </section>

            <section class="mt-8 overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm">
                <h2 class="px-5 pt-5 text-base font-semibold text-slate-900">Recent sync logs</h2>
                <table class="mt-4 min-w-full divide-y divide-slate-200 text-sm">
                    <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                        <tr><th class="px-5 py-3">Source</th><th class="px-5 py-3">Status</th><th class="px-5 py-3">Fetched</th><th class="px-5 py-3">Created</th><th class="px-5 py-3">Error</th></tr>
                    </thead>
                    <tbody class="divide-y divide-slate-100">
                        <tr v-for="run in (stats.recent_syncs as SyncRun[] | undefined) ?? []" :key="run.id">
                            <td class="px-5 py-3">#{{ run.job_source_id }}</td>
                            <td class="px-5 py-3">{{ run.status }}</td>
                            <td class="px-5 py-3">{{ run.items_fetched }}</td>
                            <td class="px-5 py-3">{{ run.items_created }}</td>
                            <td class="px-5 py-3 text-slate-500">{{ run.error_summary ?? '—' }}</td>
                        </tr>
                        <tr v-if="!((stats.recent_syncs as SyncRun[] | undefined) ?? []).length">
                            <td colspan="5" class="px-5 py-6 text-center text-slate-500">No sync runs yet.</td>
                        </tr>
                    </tbody>
                </table>
            </section>
        </div>
    </div>
</template>
