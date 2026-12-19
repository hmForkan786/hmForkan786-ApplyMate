<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue';
import { useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';
import {
    checkSavedSearch,
    deleteSavedSearch,
    listSavedSearches,
    updateSavedSearch,
    type SavedSearch,
} from '@/services/savedSearch';

/**
 * Saved Searches management.
 * Users can run, manually check alerts, toggle alerts/frequency, rename, and
 * delete their own searches. Running restores criteria into the existing Jobs
 * page; Check Now calls the existing server-side alert service and only reports
 * in-app notifications actually created.
 */
interface CheckFeedback {
    loading: boolean;
    message: string;
    error: string;
}

const router = useRouter();
const loading = ref(true);
const error = ref('');
const searches = ref<SavedSearch[]>([]);
const unreadAlerts = ref<number | null>(null);
const checkFeedback = reactive<Record<number, CheckFeedback>>({});

function feedback(id: number): CheckFeedback {
    return checkFeedback[id] ?? { loading: false, message: '', error: '' };
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        searches.value = await listSavedSearches();
    } catch {
        error.value = 'Failed to load saved searches.';
    } finally {
        loading.value = false;
    }
}

function apiErrorMessage(e: unknown, fallback: string): string {
    const message = (e as { response?: { data?: { message?: string } } })?.response?.data?.message;
    return message || fallback;
}

function checkErrorMessage(e: unknown): string {
    const status = (e as { response?: { status?: number } })?.response?.status;
    if (status === 401 || status === 419) return 'Your session expired. Please sign in again.';
    if (status === 403 || status === 404) return 'This saved search is no longer available.';
    return apiErrorMessage(e, 'Failed to check this saved search. Please try again.');
}

async function refreshAlertInfo(): Promise<void> {
    try {
        searches.value = await listSavedSearches();
    } catch {
        // Keep the current list; the successful check result is still valid.
    }

    try {
        const { data } = await api.get<{ unread?: number }>('/notifications/unread-count');
        unreadAlerts.value = data.unread ?? 0;
    } catch {
        // Unread count is supplementary; never turn a successful check into an error.
    }
}

async function checkNow(s: SavedSearch): Promise<void> {
    if (feedback(s.id).loading) return;

    checkFeedback[s.id] = { loading: true, message: '', error: '' };
    error.value = '';

    try {
        const result = await checkSavedSearch(s.id);
        Object.assign(s, result.saved_search);
        checkFeedback[s.id] = {
            loading: false,
            message: result.message || (result.alerts_created === 0
                ? 'No new alerts created. All recent matching jobs have already been checked.'
                : `${result.alerts_created} new in-app alert${result.alerts_created === 1 ? '' : 's'} created.`),
            error: '',
        };
        await refreshAlertInfo();
    } catch (e: unknown) {
        checkFeedback[s.id] = { loading: false, message: '', error: checkErrorMessage(e) };
    }
}

function runSearch(s: SavedSearch): void {
    const criteria = s.criteria ?? {};
    const query: Record<string, string> = {};
    for (const [k, v] of Object.entries(criteria)) {
        if (v === null || v === undefined || v === '') continue;
        query[k] = String(v);
    }
    router.push({ name: 'jobs', query });
}

async function toggleAlerts(s: SavedSearch): Promise<void> {
    try {
        const updated = await updateSavedSearch(s.id, { alerts_enabled: !s.alerts_enabled });
        Object.assign(s, updated);
    } catch {
        error.value = 'Failed to update alerts.';
    }
}

async function changeFrequency(s: SavedSearch, minutes: number): Promise<void> {
    try {
        const updated = await updateSavedSearch(s.id, { alert_frequency_minutes: minutes });
        Object.assign(s, updated);
    } catch {
        error.value = 'Failed to update alert frequency.';
    }
}

async function rename(s: SavedSearch): Promise<void> {
    const name = window.prompt('Rename saved search', s.name);
    if (!name || name.trim() === '' || name.trim() === s.name) return;
    try {
        const updated = await updateSavedSearch(s.id, { name: name.trim() });
        Object.assign(s, updated);
    } catch (e: unknown) {
        const msg = (e as { response?: { data?: { message?: string } } })?.response?.data?.message;
        error.value = msg || 'Failed to rename saved search.';
    }
}

async function remove(s: SavedSearch): Promise<void> {
    if (!window.confirm(`Delete saved search "${s.name}"?`)) return;
    try {
        await deleteSavedSearch(s.id);
        searches.value = searches.value.filter((x) => x.id !== s.id);
    } catch {
        error.value = 'Failed to delete saved search.';
    }
}

function criteriaSummary(s: SavedSearch): string {
    const c = s.criteria ?? {};
    const parts: string[] = [];
    if (c.q) parts.push(`q: ${c.q}`);
    if (c.company) parts.push(`company: ${c.company}`);
    if (c.location) parts.push(`location: ${c.location}`);
    if (c.country) parts.push(`country: ${c.country}`);
    if (c.remote_type) parts.push(`work: ${c.remote_type}`);
    if (c.employment_type) parts.push(`type: ${c.employment_type}`);
    if (c.sponsorship_status) parts.push(`sponsorship: ${c.sponsorship_status}`);
    if (c.min_match_score) parts.push(`min match: ${c.min_match_score}%`);
    if (c.published_within_days) parts.push(`last ${c.published_within_days}d`);
    if (c.sort) parts.push(`sort: ${c.sort}`);
    return parts.length ? parts.join(' · ') : 'No filters (all jobs)';
}

const freqLabel = (m: number): string => {
    const map: Record<number, string> = { 15: 'Every 15 min', 60: 'Hourly', 360: 'Every 6 hours', 720: 'Every 12 hours', 1440: 'Daily' };
    return map[m] ?? `${m} min`;
};

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Saved Searches" description="Save job searches, run them anytime, and use Check Now to create in-app alerts for new matching jobs." />

        <p v-if="unreadAlerts !== null" class="mb-4 text-sm text-slate-600" role="status">
            In-app unread alerts: <span class="font-medium text-emerald-700">{{ unreadAlerts }}</span>
        </p>
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading saved searches…</p>
        </div>

        <div v-else-if="searches.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No saved searches yet</p>
            <p class="mt-1 text-sm text-slate-500">Use “Save search” on the Jobs page to save your current filters.</p>
            <router-link to="/jobs" class="btn-primary mt-3 inline-block">Go to Jobs</router-link>
        </div>

        <div v-else class="space-y-4">
            <article v-for="s in searches" :key="s.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div class="min-w-0 flex-1">
                        <h3 class="text-base font-semibold text-slate-900">{{ s.name }}</h3>
                        <p class="mt-1 text-sm text-slate-600">{{ criteriaSummary(s) }}</p>
                        <p class="mt-1 text-xs text-slate-500">
                            Alerts: <span :class="s.alerts_enabled ? 'text-emerald-700 font-medium' : 'text-slate-500'">{{ s.alerts_enabled ? 'On' : 'Off' }}</span>
                            <span v-if="s.alerts_enabled"> · {{ freqLabel(s.alert_frequency_minutes) }}</span>
                            <span v-if="s.last_alerted_at"> · Last checked {{ new Date(s.last_alerted_at).toLocaleString() }}</span>
                        </p>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        <button type="button" class="btn-primary text-xs" @click="runSearch(s)">Run</button>
                        <button
                            type="button"
                            class="btn-primary text-xs"
                            :disabled="!s.alerts_enabled || feedback(s.id).loading"
                            :title="s.alerts_enabled ? 'Check this saved search for newly discovered jobs' : 'Enable alerts to check this saved search'"
                            @click="checkNow(s)"
                        >
                            {{ feedback(s.id).loading ? 'Checking…' : 'Check Now' }}
                        </button>
                        <button type="button" class="btn-secondary text-xs" @click="rename(s)">Rename</button>
                        <button type="button" class="btn-secondary text-xs" @click="toggleAlerts(s)">{{ s.alerts_enabled ? 'Disable alerts' : 'Enable alerts' }}</button>
                        <button type="button" class="btn-secondary text-xs text-red-700" @click="remove(s)">Delete</button>
                    </div>
                </div>

                <p v-if="feedback(s.id).message" class="mt-3 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-xs text-emerald-800" role="status">
                    {{ feedback(s.id).message }}
                </p>
                <p v-if="feedback(s.id).error" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700" role="alert">
                    {{ feedback(s.id).error }}
                </p>

                <div v-if="s.alerts_enabled" class="mt-3 flex items-center gap-2">
                    <label class="text-xs text-slate-600">Alert frequency</label>
                    <select class="input w-auto text-xs" :value="s.alert_frequency_minutes" @change="changeFrequency(s, Number(($event.target as HTMLSelectElement).value))">
                        <option :value="15">Every 15 min</option>
                        <option :value="60">Hourly</option>
                        <option :value="360">Every 6 hours</option>
                        <option :value="720">Every 12 hours</option>
                        <option :value="1440">Daily</option>
                    </select>
                </div>
            </article>
        </div>
    </div>
</template>

<style scoped>
.input { border: 1px solid #cbd5e1; border-radius: 0.5rem; padding: 0.4rem 0.6rem; font-size: 0.875rem; }
.btn-primary { border-radius: 0.5rem; background: #10b981; padding: 0.4rem 0.75rem; font-size: 0.75rem; font-weight: 600; color: #0f172a; }
.btn-primary:hover { background: #34d399; }
.btn-primary:disabled { cursor: not-allowed; opacity: 0.55; background: #94a3b8; }
.btn-secondary { border-radius: 0.5rem; border: 1px solid #cbd5e1; padding: 0.4rem 0.75rem; font-size: 0.75rem; font-weight: 500; color: #334155; }
.btn-secondary:hover { background: #f8fafc; }
</style>
