<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    analyzeStructure, connectSource, errorText, listSources, saveIntegration, scheduleSource,
    syncSource, type Source,
} from '@/services/jobSources';

const sources = ref<Source[]>([]);
const sourceId = ref<number | null>(null);
const method = ref('APPROVED_HTML');
const specText = ref(JSON.stringify({
    version: '1.0',
    integration_method: 'APPROVED_HTML',
    selectors: { listing_container: 'div.jobs', job_link: 'a.job-link', title: 'h2.job-title', company: 'span.company' },
    pagination: { pattern: 'https://example.com/jobs?page={page}' },
    signals: { json_ld: false, rss_hint: '', api_hint: '' },
}, null, 2));
const credentialsText = ref('');
const htmlText = ref('');
const fixtureText = ref('');
const consent = ref(false);
const interval = ref('MANUAL');
const analysis = ref<Record<string, unknown> | null>(null);
const error = ref('');
const message = ref('');
const busy = ref(false);
const evidence = ref<Record<string, boolean>>({
    safe_validation: false, method_selected: false, adapter_valid: false, test_extraction: false,
    normalization: false, duplicate_check: false, user_approval: false,
});

function parseJson(text: string, label: string): Record<string, unknown> {
    try {
        const parsed: unknown = JSON.parse(text);
        if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) throw new Error('not an object');
        return parsed as Record<string, unknown>;
    } catch {
        throw new Error(`${label} must be a valid JSON object.`);
    }
}

async function load(): Promise<void> {
    try {
        sources.value = await listSources();
        if (sources.value.length) sourceId.value = sources.value[0].id;
    } catch (err) {
        error.value = errorText(err);
    }
}

function requireSource(): number {
    if (sourceId.value === null) throw new Error('Select a source first.');
    return sourceId.value;
}

async function analyze(mode: 'deterministic' | 'ai'): Promise<void> {
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
        if (mode === 'ai' && !consent.value) throw new Error('Explicit consent is required for AI analysis.');
        if (mode === 'ai' && !fixtureText.value.trim()) throw new Error('A fixture is required for AI analysis.');
        const payload: Record<string, unknown> = {
            mode, html: htmlText.value, fixture_html: fixtureText.value || htmlText.value,
        };
        if (mode === 'ai') payload.consent = 'ALLOW_AI_ANALYSIS';
        analysis.value = await analyzeStructure(requireSource(), payload);
        message.value = mode === 'ai'
            ? 'AI suggestion saved as an unapproved draft adapter version.'
            : 'Deterministic structure analysis completed.';
    } catch (err) {
        error.value = err instanceof Error ? err.message : errorText(err);
    } finally {
        busy.value = false;
    }
}

async function save(): Promise<void> {
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
        await saveIntegration(requireSource(), {
            integration_method: method.value,
            spec: parseJson(specText.value, 'Adapter spec'),
            credentials: credentialsText.value ? parseJson(credentialsText.value, 'Credentials') : {},
        });
        message.value = 'Integration saved as DRAFT; credentials are encrypted at rest and never returned.';
        credentialsText.value = '';
    } catch (err) {
        error.value = err instanceof Error ? err.message : errorText(err);
    } finally {
        busy.value = false;
    }
}

async function connect(): Promise<void> {
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
        if (Object.values(evidence.value).some((checked) => !checked)) {
            throw new Error('All connection gates must be verified and acknowledged.');
        }
        await connectSource(requireSource(), evidence.value);
        message.value = 'Source connected. All seven connection gates were confirmed.';
    } catch (err) {
        error.value = err instanceof Error ? err.message : errorText(err);
    } finally {
        busy.value = false;
    }
}

async function schedule(): Promise<void> {
    busy.value = true;
    error.value = '';
    try {
        await scheduleSource(requireSource(), interval.value);
        message.value = `Schedule set to ${interval.value}.`;
    } catch (err) {
        error.value = errorText(err);
    } finally {
        busy.value = false;
    }
}

async function sync(): Promise<void> {
    busy.value = true;
    error.value = '';
    try {
        const result = await syncSource(requireSource());
        message.value = String(result.reason ?? `Sync completed: ${JSON.stringify(result)}`);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        busy.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Integration Configuration" description="Select a method, validate an adapter spec, then satisfy every connection gate." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <label class="block text-sm font-medium text-slate-700">Source</label>
            <select v-model.number="sourceId" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option :value="null" disabled>Select a source</option>
                <option v-for="source in sources" :key="source.id" :value="source.id">{{ source.name }} — {{ source.lifecycle_status }}</option>
            </select>
            <label class="mt-4 block text-sm font-medium text-slate-700">Integration method</label>
            <select v-model="method" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option value="OFFICIAL_API">Official API</option>
                <option value="RSS_XML">RSS / XML feed</option>
                <option value="APPROVED_HTML">Approved HTML</option>
                <option value="USER_JOB_URL">Single job URL</option>
            </select>
            <label class="mt-4 block text-sm font-medium text-slate-700">Adapter spec (JSON only, no code)</label>
            <textarea v-model="specText" rows="14" class="mt-2 w-full rounded-lg border border-slate-300 p-3 font-mono text-xs"></textarea>
            <label class="mt-4 block text-sm font-medium text-slate-700">Credentials (optional JSON, masked)</label>
            <input v-model="credentialsText" type="password" autocomplete="off" placeholder='{"token":"..."}'
                class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
            <div class="mt-4 flex gap-3">
                <button type="button" :disabled="busy" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" @click="save">Save integration</button>
                <button type="button" :disabled="busy" class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 disabled:opacity-50" @click="sync">Run sync</button>
            </div>
        </section>

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <h2 class="text-base font-semibold text-slate-900">AI structure analyzer (opt-in)</h2>
            <p class="mt-1 text-xs text-slate-500">Deterministic DOM analysis runs first. AI receives only a redacted DOM skeleton.</p>
            <label class="mt-4 block text-sm font-medium text-slate-700">Page HTML</label>
            <textarea v-model="htmlText" rows="5" class="mt-2 w-full rounded-lg border border-slate-300 p-3 font-mono text-xs"></textarea>
            <label class="mt-3 block text-sm font-medium text-slate-700">Fixture HTML for extraction test</label>
            <textarea v-model="fixtureText" rows="5" class="mt-2 w-full rounded-lg border border-slate-300 p-3 font-mono text-xs"></textarea>
            <label class="mt-3 flex items-center gap-2 text-sm text-slate-700">
                <input v-model="consent" type="checkbox" /> I consent to sending a redacted DOM skeleton to the configured AI provider.
            </label>
            <div class="mt-3 flex gap-3">
                <button type="button" :disabled="busy" class="rounded-lg border border-slate-300 px-4 py-2 text-sm text-slate-700 disabled:opacity-50" @click="analyze('deterministic')">Analyze deterministically</button>
                <button type="button" :disabled="busy" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm text-white disabled:opacity-50" @click="analyze('ai')">Suggest with AI</button>
            </div>
            <pre v-if="analysis" class="mt-4 overflow-x-auto rounded-lg bg-slate-900 p-4 text-xs text-slate-100">{{ JSON.stringify(analysis, null, 2) }}</pre>
        </section>

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <h2 class="text-base font-semibold text-slate-900">Connection gates</h2>
            <div class="mt-3 grid gap-2 sm:grid-cols-2">
                <label v-for="(checked, gate) in evidence" :key="gate" class="flex items-center gap-2 text-sm text-slate-700">
                    <input v-model="evidence[gate]" type="checkbox" /> {{ gate.replaceAll('_', ' ') }}
                </label>
            </div>
            <button type="button" :disabled="busy" class="mt-4 rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" @click="connect">Connect source</button>
        </section>

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <h2 class="text-base font-semibold text-slate-900">Scheduling</h2>
            <select v-model="interval" class="mt-3 rounded-lg border border-slate-300 px-3 py-2 text-sm">
                <option value="MANUAL">Manual only</option><option value="DAILY">Daily</option><option value="WEEKLY">Weekly</option>
                <option value="360">Every 6 hours (minimum floor)</option>
            </select>
            <button type="button" :disabled="busy" class="ml-3 rounded-lg border border-slate-300 px-4 py-2 text-sm text-slate-700 disabled:opacity-50" @click="schedule">Apply schedule</button>
        </section>
    </div>
</template>
