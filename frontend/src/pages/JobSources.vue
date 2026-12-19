<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';

/**
 * Admin source health dashboard.
 *
 * The API intentionally hides `config` (it may contain credentials) and only
 * returns the five most recent imports per source. Full history is loaded on
 * demand from the existing import-history endpoint.
 */
interface ImportRecord {
    id: number;
    status: string;
    imported_count: number;
    updated_count: number;
    duplicate_count: number;
    skipped_count: number;
    validation_failed_count: number;
    error_count: number;
    errors: string[] | null;
    error_categories: Record<string, number> | null;
    duration_ms: number | null;
    started_at: string | null;
    finished_at: string | null;
    created_at: string;
}

interface Source {
    id: number;
    name: string;
    type: string | null;
    enabled: boolean;
    health_status: string;
    consecutive_failures: number;
    last_import_status: string | null;
    last_imported_at: string | null;
    last_success_at: string | null;
    error_summary: string | null;
    imports_count?: number;
    imports?: ImportRecord[];
}

const loading = ref(true);
const sources = ref<Source[]>([]);
const error = ref('');
const busyId = ref<number | null>(null);

const expandedId = ref<number | null>(null);
const history = ref<ImportRecord[]>([]);
const historyLoading = ref(false);
const historyError = ref('');

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const { data } = await api.get('/job-sources');
        sources.value = data.sources ?? [];
    } catch {
        error.value = 'Failed to load sources. Check that you are signed in as an administrator.';
    } finally {
        loading.value = false;
    }
}

async function runImport(id: number): Promise<void> {
    busyId.value = id;
    error.value = '';
    try {
        await api.post(`/job-sources/${id}/import`, undefined, { timeout: 120_000 });
        await load();

        // Refresh the open history panel so it reflects the new run.
        if (expandedId.value === id) {
            await loadHistory(id);
        }
    } catch {
        error.value = 'Import failed. Review the source health details below.';
    } finally {
        busyId.value = null;
    }
}

async function toggleHistory(source: Source): Promise<void> {
    if (expandedId.value === source.id) {
        expandedId.value = null;
        history.value = [];
        return;
    }

    expandedId.value = source.id;
    await loadHistory(source.id);
}

async function loadHistory(id: number): Promise<void> {
    historyLoading.value = true;
    historyError.value = '';
    history.value = [];
    try {
        const { data } = await api.get(`/job-sources/${id}/import-history`);
        history.value = data.imports ?? [];
    } catch {
        historyError.value = 'Failed to load import history.';
    } finally {
        historyLoading.value = false;
    }
}

/** Latest import row already attached by the index endpoint. */
function latestImport(source: Source): ImportRecord | null {
    return source.imports?.[0] ?? null;
}

function healthStatus(source: Source): string {
    if (!source.last_imported_at) return 'unknown';
    return source.health_status || 'unknown';
}

function healthLabel(source: Source): string {
    if (!source.last_imported_at) return 'Never imported';
    return healthStatus(source);
}

function healthClasses(source: Source): string {
    const health = healthStatus(source);
    if (health === 'healthy') return 'bg-emerald-50 text-emerald-700 ring-emerald-200';
    if (health === 'degraded') return 'bg-amber-50 text-amber-700 ring-amber-200';
    if (health === 'unhealthy') return 'bg-red-50 text-red-700 ring-red-200';
    return 'bg-slate-100 text-slate-600 ring-slate-200';
}

function statusClasses(status: string): string {
    if (status === 'completed') return 'bg-emerald-50 text-emerald-700 ring-emerald-200';
    if (status === 'completed_with_errors') return 'bg-amber-50 text-amber-700 ring-amber-200';
    if (status === 'failed') return 'bg-red-50 text-red-700 ring-red-200';
    return 'bg-slate-100 text-slate-600 ring-slate-200';
}

function formatDate(value: string | null): string {
    if (!value) return 'Never';
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

function formatDuration(ms: number | null): string {
    if (ms === null || ms === undefined) return '—';
    return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`;
}

function categorySummary(categories: Record<string, number> | null): string {
    if (!categories) return '';
    return Object.entries(categories)
        .map(([name, count]) => `${name} (${count})`)
        .join(', ');
}

// --- Add source configuration -------------------------------------------------
interface SourceTypeOption {
    value: string;
    label: string;
    identifierLabel?: string;
    hint?: string;
}

const SOURCE_TYPE_OPTIONS: SourceTypeOption[] = [
    {
        value: 'greenhouse',
        label: 'Greenhouse public board',
        identifierLabel: 'Board token',
        hint: 'The public board identifier in your Greenhouse URL: boards.greenhouse.io/<board_token>',
    },
    {
        value: 'lever',
        label: 'Lever public postings',
        identifierLabel: 'Company slug',
        hint: 'The public company slug in your Lever jobs URL: jobs.lever.co/<company>',
    },
    {
        value: 'ashby',
        label: 'Ashby public board',
        identifierLabel: 'Board name',
        hint: 'The public board name in your Ashby jobs URL: jobs.ashbyhq.com/<board_name>',
    },
    {
        value: 'workable',
        label: 'Workable public careers',
        identifierLabel: 'Account subdomain',
        hint: 'The public careers subdomain: apply.workable.com/<subdomain> (uses the public widget listing).',
    },
    {
        value: 'rss',
        label: 'RSS / Atom feed',
        identifierLabel: 'Feed URL',
        hint: 'Full public feed URL (e.g. https://example.com/feed.xml).',
    },
    {
        value: 'json_api',
        label: 'JSON API endpoint',
        identifierLabel: 'Endpoint URL',
        hint: 'Public JSON endpoint returning a jobs/data array.',
    },
];

const showForm = ref(false);
const newName = ref('');
const newType = ref('greenhouse');
const newIdentifier = ref('');
const newFeedUrl = ref('');
const submitting = ref(false);
const formNotice = ref('');
const formErrors = ref<Record<string, string[]>>({});

function selectedType(): SourceTypeOption | undefined {
    return SOURCE_TYPE_OPTIONS.find((option) => option.value === newType.value);
}

async function submitSource(): Promise<void> {
    formErrors.value = {};
    formNotice.value = '';

    const config: Record<string, string> = {};
    const name = newName.value.trim();
    const typeMeta = selectedType();

    if (!name) {
        formErrors.value.name = ['A source name is required.'];
        return;
    }

    if (newType.value === 'greenhouse') {
        config.board_token = newIdentifier.value.trim();
        if (!config.board_token) {
            formErrors.value.config = ['A Greenhouse board token is required.'];
            return;
        }
    } else if (newType.value === 'lever') {
        config.company = newIdentifier.value.trim();
        if (!config.company) {
            formErrors.value.config = ['A Lever company slug is required.'];
            return;
        }
    } else if (newType.value === 'ashby') {
        config.board_name = newIdentifier.value.trim();
        if (!config.board_name) {
            formErrors.value.config = ['An Ashby board name is required.'];
            return;
        }
    } else if (newType.value === 'workable') {
        config.subdomain = newIdentifier.value.trim();
        if (!config.subdomain) {
            formErrors.value.config = ['A Workable subdomain is required.'];
            return;
        }
    } else if (newType.value === 'rss' || newType.value === 'json_api') {
        const url = newFeedUrl.value.trim();
        if (!url) {
            formErrors.value.config = [newType.value === 'rss' ? 'A feed URL is required.' : 'An endpoint URL is required.'];
            return;
        }
        config[newType.value === 'rss' ? 'feed_url' : 'endpoint'] = url;
    }

    submitting.value = true;
    try {
        await api.post('/job-sources', { name, type: newType.value, enabled: true, config });
        newName.value = '';
        newIdentifier.value = '';
        newFeedUrl.value = '';
        formNotice.value = `${typeMeta?.label ?? 'Source'} added.`;
        await load();
    } catch (requestError: any) {
        const errors = requestError?.response?.data?.errors;
        if (errors) {
            formErrors.value = Object.fromEntries(
                Object.entries(errors).map(([field, messages]) => [
                    field,
                    Array.isArray(messages) ? messages.map(String) : [String(messages)],
                ]),
            );
        } else {
            formErrors.value.general = ['Failed to create the source. Please try again.'];
        }
    } finally {
        submitting.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Job Sources" description="Monitor source health, run imports, and review diagnostics (admin)." />

        <!-- Global error state with retry -->
        <div v-if="error" class="mb-4 flex items-center justify-between gap-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            <span>{{ error }}</span>
            <button type="button" class="shrink-0 rounded-md border border-red-300 px-2 py-1 text-xs font-semibold hover:bg-red-100" @click="load">
                Retry
            </button>
        </div>

        <!-- Add source configuration (official boards + existing adapter types) -->
        <div class="mb-4 rounded-xl border border-slate-200 bg-white shadow-sm">
            <button
                type="button"
                class="flex w-full items-center justify-between px-4 py-3 text-left"
                :aria-expanded="showForm"
                @click="showForm = !showForm; formNotice = ''"
            >
                <span class="text-sm font-semibold text-slate-800">Add job source</span>
                <span class="text-xs text-slate-500">{{ showForm ? 'Hide' : 'Greenhouse · Lever · Ashby · Workable · RSS · JSON' }}</span>
            </button>

            <form v-if="showForm" class="space-y-3 border-t border-slate-100 p-4" @submit.prevent="submitSource">
                <p v-if="formNotice" class="rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-xs text-emerald-700">
                    {{ formNotice }}
                </p>
                <p v-if="formErrors.general" class="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700">
                    {{ formErrors.general.join(' ') }}
                </p>

                <div>
                    <label for="source-name" class="block text-xs font-medium text-slate-600">Source name</label>
                    <input
                        id="source-name"
                        v-model="newName"
                        type="text"
                        maxlength="255"
                        class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                        placeholder="e.g. Acme careers board"
                    />
                    <p v-if="formErrors.name" class="mt-1 text-xs text-red-600">{{ formErrors.name.join(' ') }}</p>
                </div>

                <div>
                    <label for="source-type" class="block text-xs font-medium text-slate-600">Source type</label>
                    <select
                        id="source-type"
                        v-model="newType"
                        class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    >
                        <option v-for="option in SOURCE_TYPE_OPTIONS" :key="option.value" :value="option.value">
                            {{ option.label }}
                        </option>
                    </select>
                </div>

                <!-- Official board identifier (no credentials required) -->
                <div v-if="selectedType()?.identifierLabel">
                    <label for="source-identifier" class="block text-xs font-medium text-slate-600">
                        {{ selectedType()?.identifierLabel }}
                    </label>
                    <input
                        id="source-identifier"
                        v-model="newIdentifier"
                        type="text"
                        maxlength="200"
                        class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                        :placeholder="newType === 'greenhouse' ? 'board_token' : newType === 'lever' ? 'company_slug' : newType === 'ashby' ? 'board_name' : 'subdomain'"
                    />
                    <p v-if="selectedType()?.hint" class="mt-1 text-xs text-slate-500">{{ selectedType()?.hint }}</p>
                    <p v-if="formErrors.config" class="mt-1 text-xs text-red-600">{{ formErrors.config.join(' ') }}</p>
                </div>

                <!-- Generic feed/endpoint URL for RSS and JSON adapters -->
                <div v-if="newType === 'rss' || newType === 'json_api'">
                    <label for="source-feed" class="block text-xs font-medium text-slate-600">
                        {{ selectedType()?.identifierLabel }}
                    </label>
                    <input
                        id="source-feed"
                        v-model="newFeedUrl"
                        type="url"
                        maxlength="2048"
                        class="mt-1 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                        :placeholder="newType === 'rss' ? 'https://example.com/feed.xml' : 'https://example.com/api/jobs'"
                    />
                    <p v-if="formErrors.config" class="mt-1 text-xs text-red-600">{{ formErrors.config.join(' ') }}</p>
                </div>

                <div class="flex justify-end gap-2 pt-1">
                    <button
                        type="button"
                        class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                        @click="showForm = false"
                    >
                        Cancel
                    </button>
                    <button
                        type="submit"
                        class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-60"
                        :disabled="submitting"
                    >
                        {{ submitting ? 'Adding…' : 'Add source' }}
                    </button>
                </div>
            </form>
        </div>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading sources…</p>
        </div>

        <div v-else-if="sources.length === 0" class="rounded-xl border border-dashed border-slate-300 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-700">No job sources configured</p>
            <p class="mt-1 text-sm text-slate-500">Use “Add job source” above to connect Greenhouse, Lever, Ashby, Workable, RSS, or JSON feeds.</p>
        </div>

        <div v-else class="space-y-3">
            <div v-for="s in sources" :key="s.id" class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div>
                        <div class="flex flex-wrap items-center gap-2">
                            <p class="font-medium text-slate-900">{{ s.name }}</p>
                            <span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600 ring-1 ring-slate-200">
                                {{ s.type }}
                            </span>
                            <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1" :class="s.enabled ? 'bg-emerald-50 text-emerald-700 ring-emerald-200' : 'bg-slate-100 text-slate-500 ring-slate-200'">
                                {{ s.enabled ? 'enabled' : 'disabled' }}
                            </span>
                            <span class="rounded-full px-2 py-0.5 text-xs font-semibold capitalize ring-1" :class="healthClasses(s)">
                                {{ healthLabel(s) }}
                            </span>
                        </div>
                        <p class="mt-1 text-xs text-slate-500">
                            {{ s.imports_count ?? 0 }} import run{{ (s.imports_count ?? 0) === 1 ? '' : 's' }}
                        </p>
                    </div>

                    <div class="flex gap-2">
                        <button
                            type="button"
                            class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-60"
                            :disabled="busyId === s.id || !s.enabled"
                            @click="runImport(s.id)"
                        >
                            {{ busyId === s.id ? 'Importing…' : 'Import' }}
                        </button>
                        <button
                            type="button"
                            class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                            @click="toggleHistory(s)"
                        >
                            {{ expandedId === s.id ? 'Hide history' : 'History' }}
                        </button>
                    </div>
                </div>

                <!-- Health summary: dates and consecutive failures -->
                <dl class="mt-4 grid grid-cols-2 gap-3 border-t border-slate-100 pt-3 text-xs sm:grid-cols-4">
                    <div>
                        <dt class="text-slate-500">Last successful import</dt>
                        <dd class="mt-0.5 font-medium text-slate-800">{{ formatDate(s.last_success_at) }}</dd>
                    </div>
                    <div>
                        <dt class="text-slate-500">Last attempt</dt>
                        <dd class="mt-0.5 font-medium text-slate-800">{{ formatDate(s.last_imported_at) }}</dd>
                    </div>
                    <div>
                        <dt class="text-slate-500">Last status</dt>
                        <dd class="mt-0.5 font-medium capitalize text-slate-800">{{ s.last_import_status ?? 'Never imported' }}</dd>
                    </div>
                    <div>
                        <dt class="text-slate-500">Consecutive failures</dt>
                        <dd class="mt-0.5 font-medium" :class="s.consecutive_failures > 0 ? 'text-red-700' : 'text-slate-800'">
                            {{ s.consecutive_failures }}
                        </dd>
                    </div>
                </dl>

                <!-- Last error summary from the source record -->
                <p v-if="s.error_summary" class="mt-3 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800">
                    <span class="font-semibold">Last error:</span> {{ s.error_summary }}
                </p>

                <!-- Latest import diagnostics -->
                <div v-if="latestImport(s)" class="mt-3 rounded-lg bg-slate-50 px-3 py-2 text-xs text-slate-600">
                    <div class="flex flex-wrap gap-x-4 gap-y-1">
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.imported_count }}</span> created</span>
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.updated_count }}</span> updated</span>
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.duplicate_count }}</span> duplicates</span>
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.skipped_count }}</span> skipped</span>
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.validation_failed_count }}</span> validation failures</span>
                        <span><span class="font-semibold text-slate-800">{{ latestImport(s)?.error_count }}</span> errors</span>
                        <span>Duration: <span class="font-semibold text-slate-800">{{ formatDuration(latestImport(s)?.duration_ms ?? null) }}</span></span>
                    </div>
                    <p v-if="latestImport(s)?.error_categories" class="mt-1 text-slate-500">
                        Error categories: {{ categorySummary(latestImport(s)?.error_categories ?? null) }}
                    </p>
                </div>
                <p v-else class="mt-3 text-xs text-slate-500">Never imported — run an import to populate diagnostics.</p>

                <!-- On-demand import history -->
                <div v-if="expandedId === s.id" class="mt-4 border-t border-slate-100 pt-3">
                    <p class="text-xs font-semibold uppercase tracking-wide text-slate-500">Import history</p>

                    <p v-if="historyLoading" class="mt-2 text-xs text-slate-500">Loading history…</p>
                    <p v-else-if="historyError" class="mt-2 text-xs text-red-600">{{ historyError }}</p>
                    <p v-else-if="history.length === 0" class="mt-2 text-xs text-slate-500">No import history yet.</p>

                    <div v-else class="mt-2 space-y-2">
                        <div v-for="h in history" :key="h.id" class="rounded-lg border border-slate-200 p-2 text-xs">
                            <div class="flex flex-wrap items-center justify-between gap-2">
                                <span class="rounded-full px-2 py-0.5 font-semibold capitalize ring-1" :class="statusClasses(h.status)">
                                    {{ h.status }}
                                </span>
                                <span class="text-slate-500">{{ formatDate(h.finished_at ?? h.started_at ?? h.created_at) }}</span>
                            </div>
                            <p class="mt-1 text-slate-600">
                                {{ h.imported_count }} created · {{ h.updated_count }} updated · {{ h.duplicate_count }} duplicates ·
                                {{ h.skipped_count }} skipped · {{ h.validation_failed_count }} validation failures ·
                                {{ h.error_count }} errors · {{ formatDuration(h.duration_ms) }}
                            </p>
                            <p v-if="h.error_categories" class="mt-0.5 text-slate-500">
                                Categories: {{ categorySummary(h.error_categories) }}
                            </p>
                            <ul v-if="h.errors?.length" class="mt-1 list-inside list-disc text-slate-500">
                                <li v-for="(message, index) in h.errors.slice(0, 3)" :key="index">{{ message }}</li>
                            </ul>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </div>
</template>
