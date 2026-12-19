<script setup lang="ts">
import { onMounted, ref, watch } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    approveAdapter, errorText, listSources, sourceAdapters, toggleAdapter, type AdapterVersion, type Source,
} from '@/services/jobSources';

const sources = ref<Source[]>([]);
const sourceId = ref<number | null>(null);
const adapters = ref<AdapterVersion[]>([]);
const fixtureText = ref('');
const expanded = ref<number | null>(null);
const error = ref('');
const message = ref('');
const loading = ref(false);

async function load(): Promise<void> {
    if (sourceId.value === null) return;
    loading.value = true;
    error.value = '';
    try {
        adapters.value = await sourceAdapters(sourceId.value);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function toggle(adapter: AdapterVersion): Promise<void> {
    error.value = '';
    message.value = '';
    try {
        await toggleAdapter(adapter.id, !adapter.enabled);
        adapter.enabled = !adapter.enabled;
        message.value = `Adapter version ${adapter.version} ${adapter.enabled ? 'enabled' : 'disabled'}.`;
    } catch (err) {
        error.value = errorText(err);
    }
}

async function approve(adapter: AdapterVersion): Promise<void> {
    if (!fixtureText.value.trim()) {
        error.value = 'Provide fixture HTML for re-validation before approval.';
        return;
    }
    error.value = '';
    message.value = '';
    try {
        await approveAdapter(adapter.id, fixtureText.value);
        adapter.approved = true;
        message.value = `Adapter version ${adapter.version} approved after re-validation.`;
    } catch (err) {
        error.value = errorText(err);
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
        <PageHeading title="Adapter Management" description="Versioned, declarative adapter specs. Approval requires a fixture re-test." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <div class="mb-5 flex flex-wrap gap-3">
            <select v-model.number="sourceId" class="rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option :value="null" disabled>Select a source</option>
                <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }}</option>
            </select>
            <router-link :to="sourceId ? `/job-source-library/${sourceId}/integration` : '/job-source-library'"
                class="rounded-lg border border-slate-300 px-4 py-2 text-sm text-slate-700">Open structure analyzer</router-link>
        </div>

        <div v-if="loading" class="text-sm text-slate-500">Loading…</div>
        <div v-else class="space-y-4">
            <article v-for="adapter in adapters" :key="adapter.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <h2 class="text-base font-semibold text-slate-900">Version {{ adapter.version }}</h2>
                        <p class="text-xs text-slate-500">{{ new Date(adapter.created_at).toLocaleString() }}</p>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        <span class="rounded-full px-3 py-1 text-xs font-medium" :class="adapter.approved ? 'bg-emerald-50 text-emerald-700' : 'bg-amber-50 text-amber-700'">
                            {{ adapter.approved ? 'Approved' : 'Draft — approval required' }}
                        </span>
                        <span v-if="adapter.approved" class="rounded-full bg-slate-100 px-3 py-1 text-xs text-slate-600">
                            {{ adapter.enabled ? 'Enabled' : 'Disabled' }}
                        </span>
                        <button v-if="adapter.approved" type="button" class="rounded-lg border border-slate-300 px-3 py-1 text-xs text-slate-700"
                            @click="toggle(adapter)">{{ adapter.enabled ? 'Disable version' : 'Enable version' }}</button>
                    </div>
                </div>
                <button type="button" class="mt-3 text-sm text-emerald-700 hover:underline" @click="expanded = expanded === adapter.id ? null : adapter.id">
                    {{ expanded === adapter.id ? 'Hide spec' : 'View spec' }}
                </button>
                <pre v-if="expanded === adapter.id" class="mt-2 overflow-x-auto rounded-lg bg-slate-900 p-4 text-xs text-slate-100">{{ JSON.stringify(adapter.spec, null, 2) }}</pre>
                <div v-if="!adapter.approved" class="mt-3 space-y-2">
                    <textarea v-model="fixtureText" rows="3" placeholder="Fixture HTML used for the approval re-test"
                        class="w-full rounded-lg border border-slate-300 p-3 font-mono text-xs"></textarea>
                    <button type="button" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm text-white" @click="approve(adapter)">Approve after re-validation</button>
                </div>
            </article>
            <p v-if="!adapters.length" class="text-sm text-slate-500">No adapter versions yet.</p>
        </div>
    </div>
</template>
