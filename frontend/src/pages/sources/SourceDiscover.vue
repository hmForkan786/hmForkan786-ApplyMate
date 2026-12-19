<script setup lang="ts">
import { ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { decideDiscovery, discover, errorText, type DiscoveryResult } from '@/services/jobSources';
import { safeExternalUrl } from '@/utils/url';

const examples = [
    'Find international job aggregator websites',
    'Find remote job portals',
    'Find international NGO job websites',
    'Find academic and research job portals',
    'Find websites listing visa-sponsored jobs',
    'Find fully funded research opportunities',
];
const query = ref('');
const results = ref<DiscoveryResult[]>([]);
const provider = ref<Record<string, unknown>>({});
const loading = ref(false);
const error = ref('');
const message = ref('');

async function run(): Promise<void> {
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const data = await discover(query.value);
        results.value = data.results ?? [];
        provider.value = data.provider ?? {};
        if (!data.provider?.live) {
            message.value = 'Search provider is not a live source. Results are fixtures and must not be treated as discovery.';
        }
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function decide(result: DiscoveryResult, decision: string): Promise<void> {
    try {
        await decideDiscovery(result.id, decision);
        result.decision = decision;
        message.value = `Discovery marked ${decision}. No source was auto-integrated.`;
    } catch (err) {
        error.value = errorText(err);
    }
}

function evidenceUrls(result: DiscoveryResult): string[] {
    return (result.evidence_urls ?? []).filter((url) => safeExternalUrl(url) !== null);
}
</script>

<template>
    <div>
        <PageHeading title="Discover with AI" description="Real search-provider results with evidence links. Nothing is integrated automatically." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <form class="space-y-3" @submit.prevent="run">
                <label class="block text-sm font-medium text-slate-700">Natural-language discovery query</label>
                <input v-model="query" type="text" maxlength="500" placeholder="Find remote job portals"
                    class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                <div class="flex flex-wrap gap-2">
                    <button v-for="example in examples" :key="example" type="button"
                        class="rounded-full bg-slate-100 px-3 py-1 text-xs text-slate-600 hover:bg-slate-200"
                        @click="query = example">{{ example }}</button>
                </div>
                <button type="submit" :disabled="loading || !query.trim()"
                    class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50">Search</button>
            </form>
        </section>

        <p class="mt-3 text-xs text-slate-500">
            Provider: {{ String(provider.name ?? 'unknown') }} — {{ provider.live ? 'live search configured' : 'fixture / not live' }}
        </p>

        <div v-if="loading" class="mt-6 text-sm text-slate-500">Searching…</div>
        <div v-else class="mt-6 space-y-4">
            <article v-for="result in results" :key="result.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div>
                        <h2 class="text-base font-semibold text-slate-900">{{ result.website_name }}</h2>
                        <a v-if="safeExternalUrl(result.url)" :href="safeExternalUrl(result.url) ?? undefined" target="_blank" rel="noopener noreferrer" class="text-sm text-emerald-700 hover:underline">{{ result.url }}</a>
                    </div>
                    <span class="rounded-full bg-slate-100 px-3 py-1 text-xs text-slate-600">Confidence {{ result.confidence_score }} — {{ result.decision }}</span>
                </div>
                <p class="mt-2 text-sm text-slate-600">{{ result.description ?? 'No description provided.' }}</p>
                <p class="mt-1 text-xs text-slate-500">{{ result.confidence_basis }}</p>
                <div class="mt-3 flex flex-wrap gap-3 text-xs">
                    <a v-for="url in evidenceUrls(result)" :key="url" :href="safeExternalUrl(url) ?? undefined" target="_blank" rel="noopener noreferrer"
                        class="text-emerald-700 hover:underline">Evidence: {{ url }}</a>
                </div>
                <div class="mt-4 flex gap-2">
                    <button type="button" class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs text-white" @click="decide(result, 'APPROVED')">Save / approve</button>
                    <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs text-slate-700" @click="decide(result, 'SAVED')">Save only</button>
                    <button type="button" class="rounded-lg border border-red-200 px-3 py-1.5 text-xs text-red-700" @click="decide(result, 'REJECTED')">Reject</button>
                </div>
            </article>
            <p v-if="!results.length" class="text-sm text-slate-500">No evidence-backed results yet.</p>
        </div>
    </div>
</template>
