<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useRoute } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import { errorText, getSource, updateSource, type Source } from '@/services/jobSources';

const route = useRoute();
const id = Number(route.params.id);
const source = ref<Source | null>(null);
const loading = ref(true);
const error = ref('');
const message = ref('');

const metadata = ref<Record<string, string>>({
    name: '', source_category: '', country_or_region: '', description: '', user_notes: '', priority: '0',
});

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        source.value = await getSource(id);
        metadata.value = {
            name: source.value.name,
            source_category: source.value.source_category ?? '',
            country_or_region: source.value.country_or_region ?? '',
            description: source.value.description ?? '',
            user_notes: source.value.user_notes ?? '',
            priority: String(source.value.priority ?? 0),
        };
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function save(): Promise<void> {
    error.value = '';
    message.value = '';
    try {
        await updateSource(id, { ...metadata.value, priority: Number(metadata.value.priority || 0) });
        message.value = 'Metadata saved.';
        await load();
    } catch (err) {
        error.value = errorText(err);
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Source Details" description="Overview, editable metadata and provenance statistics." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>
        <p v-if="loading" class="text-sm text-slate-500">Loading…</p>

        <template v-if="source">
            <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"><p class="text-xs text-slate-500">Lifecycle</p><p class="mt-1 text-lg font-semibold">{{ source.lifecycle_status }}</p></div>
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"><p class="text-xs text-slate-500">Verification</p><p class="mt-1 text-lg font-semibold">{{ source.verification_status }}</p></div>
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"><p class="text-xs text-slate-500">Health</p><p class="mt-1 text-lg font-semibold">{{ source.health_status }} ({{ source.health_score }})</p></div>
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"><p class="text-xs text-slate-500">Jobs discovered / active</p><p class="mt-1 text-lg font-semibold">{{ source.discovered_jobs_count }} / {{ source.active_jobs_count }}</p></div>
            </div>

            <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Canonical URL</h2>
                <p class="mt-2 break-all text-sm text-slate-600">{{ source.canonical_url ?? source.base_url ?? '—' }}</p>
                <p class="mt-2 text-xs text-slate-500">Discovered via {{ source.discovery_method ?? 'unknown' }} · last attempt {{ source.last_attempted_sync_at ?? 'never' }} · last success {{ source.last_successful_sync_at ?? 'never' }}</p>
            </section>

            <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Metadata editor</h2>
                <form class="mt-4 grid gap-4 sm:grid-cols-2" @submit.prevent="save">
                    <label class="text-sm">Name<input v-model="metadata.name" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                    <label class="text-sm">Category<input v-model="metadata.source_category" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                    <label class="text-sm">Country / region<input v-model="metadata.country_or_region" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                    <label class="text-sm">Priority<input v-model="metadata.priority" type="number" min="0" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2" /></label>
                    <label class="text-sm sm:col-span-2">Description<textarea v-model="metadata.description" rows="2" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"></textarea></label>
                    <label class="text-sm sm:col-span-2">User notes<textarea v-model="metadata.user_notes" rows="2" class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2"></textarea></label>
                    <button type="submit" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white sm:col-span-2">Save metadata</button>
                </form>
            </section>

            <div class="mt-4 flex flex-wrap gap-3 text-sm">
                <router-link :to="`/job-source-library/${id}/integration`" class="text-emerald-700 hover:underline">Integration configuration</router-link>
                <router-link :to="`/job-source-library/${id}/test`" class="text-emerald-700 hover:underline">Test connection</router-link>
                <router-link :to="`/job-source-library/${id}/sync-history`" class="text-emerald-700 hover:underline">Sync history</router-link>
                <router-link :to="`/job-source-library/${id}/health`" class="text-emerald-700 hover:underline">Health checks</router-link>
                <router-link :to="`/job-source-library/${id}/adapters`" class="text-emerald-700 hover:underline">Adapters</router-link>
            </div>
        </template>
    </div>
</template>
