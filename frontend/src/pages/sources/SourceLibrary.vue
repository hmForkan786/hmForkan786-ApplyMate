<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import DiagnosisPanel from '@/components/sources/DiagnosisPanel.vue';
import { deleteSource, diagnoseSource, errorText, listSources, type Source, type SourceDiagnosis } from '@/services/jobSources';

const sources = ref<Source[]>([]);
const loading = ref(true);
const error = ref('');
const message = ref('');
const search = ref('');
const status = ref('');
const diagnosis = ref<SourceDiagnosis | null>(null);
const diagnosing = ref<number | null>(null);

function badgeClass(value: string): string {
    if (['CONNECTED', 'HEALTHY', 'VERIFIED'].includes(value)) return 'bg-emerald-50 text-emerald-700 ring-emerald-200';
    if (['PENDING_REVIEW', 'VALIDATING', 'DEGRADED', 'UNVERIFIED'].includes(value)) return 'bg-amber-50 text-amber-700 ring-amber-200';
    return 'bg-slate-100 text-slate-600 ring-slate-200';
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        sources.value = await listSources({ search: search.value || undefined, status: status.value || undefined });
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function remove(source: Source): Promise<void> {
    if (!window.confirm(`Remove ${source.name}? Previously collected jobs are preserved.`)) return;
    try {
        await deleteSource(source.id);
        message.value = 'Source removed. Collected jobs were preserved.';
        await load();
    } catch (err) {
        error.value = errorText(err);
    }
}

async function diagnose(source: Source): Promise<void> {
    diagnosing.value = source.id;
    error.value = '';
    try {
        diagnosis.value = await diagnoseSource(source.id);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        diagnosing.value = null;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Source Library" description="User-owned sources with explicit lifecycle and health state." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>
        <div v-if="diagnosis" class="mb-4">
            <DiagnosisPanel :diagnosis="diagnosis" @dismiss="diagnosis = null" />
        </div>

        <form class="mb-5 flex flex-wrap gap-3" @submit.prevent="load">
            <input v-model="search" type="search" placeholder="Search name or URL"
                class="rounded-lg border border-slate-300 px-3 py-2 text-sm" />
            <select v-model="status" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option value="">All statuses</option>
                <option value="PENDING_REVIEW">Pending review</option>
                <option value="VALIDATING">Validating</option>
                <option value="INTEGRATION_READY">Integration ready</option>
                <option value="CONNECTED">Connected</option>
                <option value="SYNCING">Syncing</option>
                <option value="DEGRADED">Degraded</option>
                <option value="FAILED">Failed</option>
                <option value="DISABLED">Disabled</option>
            </select>
            <button type="submit" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white hover:bg-emerald-700">Apply</button>
            <router-link to="/job-source-library/add" class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">Add website</router-link>
        </form>

        <p v-if="loading" class="text-sm text-slate-500">Loading…</p>
        <div v-else class="table-scroll max-h-[calc(100vh-15rem)] overflow-auto rounded-xl border border-slate-200 bg-white shadow-sm">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead class="sticky top-0 z-10 bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                    <tr>
                        <th class="px-4 py-3">Name</th><th class="px-4 py-3">URL</th><th class="px-4 py-3">Lifecycle</th>
                        <th class="px-4 py-3">Health</th><th class="px-4 py-3">Jobs</th><th class="px-4 py-3">Actions</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-slate-100">
                    <tr v-for="source in sources" :key="source.id">
                        <td class="max-w-[14rem] truncate px-4 py-3 font-medium text-slate-800" :title="source.name">{{ source.name }}</td>
                        <td class="max-w-xs truncate px-4 py-3 text-slate-500" :title="source.canonical_url ?? source.base_url ?? '—'">{{ source.canonical_url ?? source.base_url ?? '—' }}</td>
                        <td class="whitespace-nowrap px-4 py-3"><span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="badgeClass(source.lifecycle_status)">{{ source.lifecycle_status }}</span></td>
                        <td class="whitespace-nowrap px-4 py-3"><span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="badgeClass(source.health_status)">{{ source.health_status }}</span></td>
                        <td class="px-4 py-3">{{ source.discovered_jobs_count }}</td>
                        <td class="whitespace-nowrap px-4 py-3">
                            <div class="flex flex-wrap gap-2 text-xs">
                                <router-link :to="`/job-source-library/${source.id}`" class="text-emerald-700 hover:underline">Details</router-link>
                                <router-link :to="`/job-source-library/${source.id}/integration`" class="text-emerald-700 hover:underline">Configure</router-link>
                                <router-link :to="`/job-source-library/${source.id}/test`" class="text-emerald-700 hover:underline">Test</router-link>
                                <button type="button" class="text-slate-600 hover:underline disabled:opacity-50" :disabled="diagnosing === source.id" @click="diagnose(source)">
                                    {{ diagnosing === source.id ? 'Checking…' : 'Diagnose' }}
                                </button>
                                <button type="button" class="text-red-600 hover:underline" @click="remove(source)">Remove</button>
                            </div>
                        </td>
                    </tr>
                    <tr v-if="!sources.length"><td colspan="6" class="px-4 py-6 text-center text-slate-500">No sources found.</td></tr>
                </tbody>
            </table>
        </div>
    </div>
</template>

<style scoped>
/* Always-visible, draggable scrollbars (WebView2 hides overlay scrollbars). */
.table-scroll {
    scrollbar-width: thin;
    scrollbar-color: #94a3b8 #f1f5f9;
}

.table-scroll::-webkit-scrollbar {
    width: 10px;
    height: 10px;
}

.table-scroll::-webkit-scrollbar-track {
    background: #f1f5f9;
}

.table-scroll::-webkit-scrollbar-thumb {
    background: #94a3b8;
    border: 2px solid #f1f5f9;
    border-radius: 9999px;
}

.table-scroll::-webkit-scrollbar-thumb:hover {
    background: #64748b;
}
</style>
