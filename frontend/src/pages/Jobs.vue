<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import { createApplication } from '@/services/application';
import { getJobDetail, getJobReadiness, listJobs, listSavedJobs, saveJob, unsaveJob } from '@/services/job';
import type { JobFilters } from '@/services/job';
import { createSavedSearch } from '@/services/savedSearch';
import type { Job, JobDetailResponse, JobMatch, ReadinessAssessment, ReadinessChecklistItem } from '@/types/job';

/**
 * Jobs discovery page.
 *
 * Filtering and sorting are authoritative on the backend (pagination occurs
 * after filtering). UI state is mirrored to the route query so searches are
 * bookmarkable/preserved where practical, without redesigning unrelated pages.
 */
const route = useRoute();
const router = useRouter();

const loading = ref(true);
const error = ref('');
const jobs = ref<Job[]>([]);
const savedIds = ref<Set<number>>(new Set());
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);
const expanded = ref<number | null>(null);
const detailCache = ref<Record<number, JobDetailResponse>>({});
const detailLoading = ref<number | null>(null);
const detailError = ref<Record<number, string>>({});

const readinessCache = ref<Record<number, ReadinessAssessment>>({});
const readinessLoading = ref<number | null>(null);
const readinessError = ref<Record<number, string>>({});

// Save current search (criteria only, no page)
const showSaveSearch = ref(false);
const saveSearchName = ref('');
const saveSearchAlerts = ref(false);
const saveSearchFrequency = ref(1440);
const saveSearchStatus = ref('');
const saveSearchError = ref('');

// Filters (string-backed for inputs; converted before API call)
const q = ref('');
const company = ref('');
const location = ref('');
const country = ref('');
const remoteType = ref('');
const employmentType = ref('');
const sponsorship = ref('');
const jobSourceId = ref('');
const salaryMin = ref('');
const salaryMax = ref('');
const minMatchScore = ref('');
const publishedWithinDays = ref('');
const includeExpired = ref(false);
const sort = ref('relevance');

const queryString = (v: unknown): string => (typeof v === 'string' ? v : '');

function hydrateFromRoute(): void {
    const qy = route.query;
    q.value = queryString(qy.q);
    company.value = queryString(qy.company);
    location.value = queryString(qy.location);
    country.value = queryString(qy.country);
    remoteType.value = queryString(qy.remote_type);
    employmentType.value = queryString(qy.employment_type);
    sponsorship.value = queryString(qy.sponsorship_status);
    jobSourceId.value = queryString(qy.job_source_id);
    salaryMin.value = queryString(qy.salary_min);
    salaryMax.value = queryString(qy.salary_max);
    minMatchScore.value = queryString(qy.min_match_score);
    publishedWithinDays.value = queryString(qy.published_within_days);
    includeExpired.value = queryString(qy.include_expired) === '1' || queryString(qy.include_expired) === 'true';
    sort.value = queryString(qy.sort) || 'relevance';
    const p = Number.parseInt(queryString(qy.page), 10);
    page.value = Number.isFinite(p) && p > 0 ? p : 1;
}

function buildFilters(targetPage: number): JobFilters {
    const f: JobFilters = { sort: sort.value || 'relevance', page: targetPage, per_page: 15 };
    if (q.value.trim()) f.q = q.value.trim();
    if (company.value.trim()) f.company = company.value.trim();
    if (location.value.trim()) f.location = location.value.trim();
    if (country.value.trim()) f.country = country.value.trim();
    if (remoteType.value) f.remote_type = remoteType.value;
    if (employmentType.value.trim()) f.employment_type = employmentType.value.trim();
    if (sponsorship.value) f.sponsorship_status = sponsorship.value;
    if (jobSourceId.value) f.job_source_id = Number.parseInt(jobSourceId.value, 10);
    if (salaryMin.value !== '') f.salary_min = Number.parseInt(salaryMin.value, 10);
    if (salaryMax.value !== '') f.salary_max = Number.parseInt(salaryMax.value, 10);
    if (minMatchScore.value !== '') f.min_match_score = Number.parseInt(minMatchScore.value, 10);
    if (publishedWithinDays.value) f.published_within_days = Number.parseInt(publishedWithinDays.value, 10);
    if (includeExpired.value) f.include_expired = true;
    return f;
}

function currentCriteria(): Record<string, unknown> {
    const f = buildFilters(1);
    const { page: _p, per_page: _pp, ...criteria } = f as Record<string, unknown>;
    return criteria;
}

async function submitSaveSearch(): Promise<void> {
    saveSearchError.value = '';
    saveSearchStatus.value = '';
    const name = saveSearchName.value.trim();
    if (!name) {
        saveSearchError.value = 'Please enter a name for this saved search.';
        return;
    }
    try {
        await createSavedSearch({
            name,
            criteria: currentCriteria(),
            alerts_enabled: saveSearchAlerts.value,
            alert_frequency_minutes: saveSearchFrequency.value,
        });
        saveSearchStatus.value = 'Saved search created.';
        saveSearchName.value = '';
        saveSearchAlerts.value = false;
        saveSearchFrequency.value = 1440;
        showSaveSearch.value = false;
    } catch (e: unknown) {
        const data = (e as { response?: { data?: { message?: string; errors?: Record<string, string[]> } } })?.response?.data;
        const firstErr = data?.errors ? Object.values(data.errors)[0]?.[0] : null;
        saveSearchError.value = firstErr || data?.message || 'Failed to save search.';
    }
}

async function syncRoute(targetPage = page.value): Promise<void> {
    const query: Record<string, string> = {};
    const set = (k: string, v: string) => {
        if (v && v.trim()) query[k] = v.trim();
    };
    set('q', q.value);
    set('company', company.value);
    set('location', location.value);
    set('country', country.value);
    set('remote_type', remoteType.value);
    set('employment_type', employmentType.value);
    set('sponsorship_status', sponsorship.value);
    set('job_source_id', jobSourceId.value);
    set('salary_min', salaryMin.value);
    set('salary_max', salaryMax.value);
    set('min_match_score', minMatchScore.value);
    set('published_within_days', publishedWithinDays.value);
    if (includeExpired.value) query.include_expired = '1';
    if (sort.value && sort.value !== 'relevance') query.sort = sort.value;
    if (targetPage > 1) query.page = String(targetPage);
    await router.replace({ query });
}

async function loadSaved(): Promise<void> {
    try {
        const saved = await listSavedJobs();
        savedIds.value = new Set(saved.map((j) => j.id));
    } catch {
        // non-fatal
    }
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const filters = buildFilters(page.value);
        const res = await listJobs(filters);
        jobs.value = res.data;
        page.value = res.current_page;
        lastPage.value = res.last_page;
        total.value = res.total;
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        error.value = status === 422 ? 'Some filters are invalid. Check salary range and try again.' : 'Failed to load jobs.';
        jobs.value = [];
        total.value = 0;
    } finally {
        loading.value = false;
    }
}

async function search(): Promise<void> {
    page.value = 1;
    await syncRoute(1);
    await load();
}

async function goToPage(p: number): Promise<void> {
    page.value = p;
    await syncRoute(p);
    await load();
}

function resetFilters(): void {
    q.value = '';
    company.value = '';
    location.value = '';
    country.value = '';
    remoteType.value = '';
    employmentType.value = '';
    sponsorship.value = '';
    jobSourceId.value = '';
    salaryMin.value = '';
    salaryMax.value = '';
    minMatchScore.value = '';
    publishedWithinDays.value = '';
    includeExpired.value = false;
    sort.value = 'relevance';
    void search();
}

async function toggleSave(job: Job): Promise<void> {
    try {
        if (savedIds.value.has(job.id)) {
            await unsaveJob(job.id);
            savedIds.value.delete(job.id);
        } else {
            await saveJob(job.id);
            savedIds.value.add(job.id);
        }
        savedIds.value = new Set(savedIds.value);
    } catch {
        // ignore
    }
}

async function track(job: Job): Promise<void> {
    try {
        await createApplication({ job_listing_id: job.id, status: 'draft' });
        await router.push('/applications');
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        if (status === 409) {
            await router.push('/applications');
        }
    }
}

async function toggleDetail(job: Job): Promise<void> {
    if (expanded.value === job.id) {
        expanded.value = null;
        return;
    }
    expanded.value = job.id;
    if (!detailCache.value[job.id]) {
        detailLoading.value = job.id;
        detailError.value = { ...detailError.value, [job.id]: '' };
        try {
            const detail = await getJobDetail(job.id);
            detailCache.value = { ...detailCache.value, [job.id]: detail };
        } catch {
            detailError.value = { ...detailError.value, [job.id]: 'Failed to load job details.' };
        } finally {
            detailLoading.value = null;
        }
    }
    if (!readinessCache.value[job.id]) {
        readinessLoading.value = job.id;
        readinessError.value = { ...readinessError.value, [job.id]: '' };
        try {
            const r = await getJobReadiness(job.id);
            readinessCache.value = { ...readinessCache.value, [job.id]: r.readiness };
        } catch {
            readinessError.value = { ...readinessError.value, [job.id]: 'Failed to load readiness.' };
        } finally {
            readinessLoading.value = null;
        }
    }
}

function readinessFor(jobId: number): ReadinessAssessment | undefined {
    return readinessCache.value[jobId];
}

function readinessStatusLabel(status: string): string {
    const map: Record<string, string> = {
        ready: 'Ready',
        ready_with_warnings: 'Ready with warnings',
        needs_preparation: 'Needs preparation',
        unknown_insufficient_evidence: 'Unknown / insufficient evidence',
    };
    return map[status] ?? status;
}

function readinessStatusClass(status: string): string {
    const map: Record<string, string> = {
        ready: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        ready_with_warnings: 'bg-amber-50 text-amber-800 ring-amber-200',
        needs_preparation: 'bg-red-50 text-red-700 ring-red-200',
        unknown_insufficient_evidence: 'bg-slate-50 text-slate-600 ring-slate-200',
    };
    return map[status] ?? map.unknown_insufficient_evidence;
}

async function toggleReadinessItem(job: Job, item: ReadinessChecklistItem): Promise<void> {
    const current = readinessCache.value[job.id];
    if (!current) return;
    const updated = current.checklist.map((c) =>
        c.id === item.id ? { ...c, completed: !c.completed } : c
    );
    readinessCache.value = {
        ...readinessCache.value,
        [job.id]: { ...current, checklist: updated },
    };
    // Persist only if an application exists for this job (tracked). We don't have app id here; skip persistence in Job view.
}

function detailJob(job: Job): Job {
    return detailCache.value[job.id]?.job ?? job;
}

function detailMatch(jobId: number): JobMatch | null | undefined {
    return detailCache.value[jobId]?.match;
}

function safeApplyUrl(jobId: number): string | null {
    const d = detailCache.value[jobId];
    if (d) return d.apply_url ?? null;
    // Fallback: only allow obvious safe http/https URLs client-side.
    const url = jobs.value.find((j) => j.id === jobId)?.source_url ?? null;
    if (!url) return null;
    try {
        const u = new URL(url);
        return u.protocol === 'http:' || u.protocol === 'https:' ? url : null;
    } catch {
        return null;
    }
}

function lifecycleStatus(job: Job): string {
    return (job.lifecycle_status as string | undefined) ?? (() => {
        const today = new Date();
        today.setHours(0, 0, 0, 0);
        const parse = (v: string | null | undefined) => {
            if (!v) return null;
            const d = new Date(v);
            return Number.isNaN(d.getTime()) ? null : d;
        };
        const exp = parse(job.expires_at);
        const ddl = parse(job.application_deadline);
        if (exp && exp < today) return 'expired';
        if (ddl && ddl < today) return 'past_deadline';
        if (exp || ddl) return 'active';
        return 'unknown_expiry';
    })();
}

function lifecycleLabel(job: Job): string {
    if (job.lifecycle_label) return job.lifecycle_label;
    const map: Record<string, string> = {
        expired: 'Expired',
        past_deadline: 'Past application deadline',
        active: 'Active',
        unknown_expiry: 'Missing/unknown expiry',
    };
    return map[lifecycleStatus(job)] ?? 'Unknown';
}

function lifecycleClass(status: string): string {
    const map: Record<string, string> = {
        active: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        expired: 'bg-red-50 text-red-700 ring-red-200',
        past_deadline: 'bg-amber-50 text-amber-800 ring-amber-200',
        unknown_expiry: 'bg-slate-50 text-slate-600 ring-slate-200',
    };
    return map[status] ?? map.unknown_expiry;
}

function formatDate(value: string | null | undefined): string {
    if (!value) return 'Not specified';
    const d = new Date(value);
    return Number.isNaN(d.getTime()) ? String(value) : d.toLocaleDateString();
}

function formatDateTime(value: string | null | undefined): string {
    if (!value) return 'Not available';
    const d = new Date(value);
    return Number.isNaN(d.getTime()) ? String(value) : d.toLocaleString();
}

function qualityLabel(q: string | null | undefined): string {
    if (!q) return 'Unknown';
    return q.charAt(0).toUpperCase() + q.slice(1);
}

function eligibilityStatusLabel(status: string): string {
    const map: Record<string, string> = {
        met: 'Met',
        missing: 'Missing',
        unknown: 'Unknown / insufficient evidence',
        potential_blocker: 'Potential blocker',
    };
    return map[status] ?? status;
}

function eligibilityStatusClass(status: string): string {
    const map: Record<string, string> = {
        met: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        missing: 'bg-red-50 text-red-700 ring-red-200',
        unknown: 'bg-slate-50 text-slate-600 ring-slate-200',
        potential_blocker: 'bg-amber-50 text-amber-800 ring-amber-200',
    };
    return map[status] ?? map.unknown;
}

function eligibilitySummaryLabel(status: string): string {
    const labels: Record<string, string> = {
        confirmed_eligible: 'Confirmed eligible',
        potentially_eligible: 'Potentially eligible',
        needs_verification: 'Needs verification',
        likely_ineligible: 'Likely ineligible',
    };
    return labels[status] ?? status.replace(/_/g, ' ');
}

function eligibilitySummaryClass(status: string): string {
    const classes: Record<string, string> = {
        confirmed_eligible: 'bg-emerald-100 text-emerald-800 ring-emerald-200',
        potentially_eligible: 'bg-sky-100 text-sky-800 ring-sky-200',
        needs_verification: 'bg-amber-100 text-amber-800 ring-amber-200',
        likely_ineligible: 'bg-red-100 text-red-800 ring-red-200',
    };
    return classes[status] ?? 'bg-slate-100 text-slate-700 ring-slate-200';
}

const sourceOptions = computed(() => {
    const map = new Map<number, string>();
    for (const j of jobs.value) {
        if (j.job_source_id && j.source?.name) map.set(j.job_source_id, j.source.name);
    }
    return Array.from(map.entries()).map(([id, name]) => ({ id, name }));
});

const activeFilters = computed(() => {
    const list: { key: string; label: string; clear: () => void }[] = [];
    if (q.value.trim()) list.push({ key: 'q', label: `Search: ${q.value.trim()}`, clear: () => { q.value = ''; } });
    if (company.value.trim()) list.push({ key: 'company', label: `Company: ${company.value.trim()}`, clear: () => { company.value = ''; } });
    if (location.value.trim()) list.push({ key: 'location', label: `Location: ${location.value.trim()}`, clear: () => { location.value = ''; } });
    if (country.value.trim()) list.push({ key: 'country', label: `Country: ${country.value.trim()}`, clear: () => { country.value = ''; } });
    if (remoteType.value) list.push({ key: 'remote', label: `Work: ${remoteType.value.replace('_', ' ')}`, clear: () => { remoteType.value = ''; } });
    if (employmentType.value.trim()) list.push({ key: 'emp', label: `Type: ${employmentType.value.trim()}`, clear: () => { employmentType.value = ''; } });
    if (sponsorship.value) list.push({ key: 'sponsor', label: `Sponsorship: ${sponsorship.value}`, clear: () => { sponsorship.value = ''; } });
    if (jobSourceId.value) list.push({ key: 'source', label: 'Source filter', clear: () => { jobSourceId.value = ''; } });
    if (salaryMin.value !== '') list.push({ key: 'smin', label: `Salary min: ${salaryMin.value}`, clear: () => { salaryMin.value = ''; } });
    if (salaryMax.value !== '') list.push({ key: 'smax', label: `Salary max: ${salaryMax.value}`, clear: () => { salaryMax.value = ''; } });
    if (minMatchScore.value !== '') list.push({ key: 'ms', label: `Min match: ${minMatchScore.value}%`, clear: () => { minMatchScore.value = ''; } });
    if (publishedWithinDays.value) list.push({ key: 'rec', label: `Last ${publishedWithinDays.value} days`, clear: () => { publishedWithinDays.value = ''; } });
    if (includeExpired.value) list.push({ key: 'expired', label: 'Includes expired/past deadline', clear: () => { includeExpired.value = false; } });
    return list;
});

const sponsorshipLabel = (status: string): string => {
    const map: Record<string, string> = { supported: 'Sponsorship', unavailable: 'No sponsorship', unknown: 'Unknown' };
    return map[status] ?? status;
};

const sponsorshipClass = (status: string): string => {
    const map: Record<string, string> = {
        supported: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
        unavailable: 'bg-red-50 text-red-700 ring-red-200',
        unknown: 'bg-slate-50 text-slate-600 ring-slate-200',
    };
    return map[status] ?? map.unknown;
};

async function clearOne(clear: () => void): Promise<void> {
    clear();
    await search();
}

onMounted(async () => {
    hydrateFromRoute();
    await Promise.all([loadSaved(), load()]);
});
</script>

<template>
    <div>
        <PageHeading title="Jobs" description="Search and filter job listings. Filters are applied on the server." />

        <form class="mb-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm" @submit.prevent="search">
            <div class="grid grid-cols-1 gap-3 md:grid-cols-4">
                <input v-model="q" type="text" class="input" placeholder="Keyword (title, company, description…)" aria-label="Keyword" />
                <input v-model="company" type="text" class="input" placeholder="Company" aria-label="Company" />
                <input v-model="location" type="text" class="input" placeholder="Location / city" aria-label="Location" />
                <input v-model="country" type="text" class="input" placeholder="Country" aria-label="Country" />
                <select v-model="remoteType" class="input" aria-label="Remote type">
                    <option value="">Any work type</option>
                    <option value="remote">Remote</option>
                    <option value="hybrid">Hybrid</option>
                    <option value="on_site">On-site</option>
                </select>
                <input v-model="employmentType" type="text" class="input" placeholder="Employment type" aria-label="Employment type" />
                <select v-model="sponsorship" class="input" aria-label="Sponsorship">
                    <option value="">Any sponsorship</option>
                    <option value="supported">Supported</option>
                    <option value="unavailable">Unavailable</option>
                    <option value="unknown">Unknown</option>
                </select>
                <select v-model="jobSourceId" class="input" aria-label="Job source">
                    <option value="">Any source</option>
                    <option v-for="s in sourceOptions" :key="s.id" :value="String(s.id)">{{ s.name }}</option>
                </select>
                <input v-model="salaryMin" type="number" min="0" class="input" placeholder="Salary min" aria-label="Salary min" />
                <input v-model="salaryMax" type="number" min="0" class="input" placeholder="Salary max" aria-label="Salary max" />
                <input v-model="minMatchScore" type="number" min="0" max="100" class="input" placeholder="Min match score" aria-label="Min match score" />
                <select v-model="publishedWithinDays" class="input" aria-label="Published recency">
                    <option value="">Any time</option>
                    <option value="1">Last 24 hours</option>
                    <option value="7">Last 7 days</option>
                    <option value="14">Last 14 days</option>
                    <option value="30">Last 30 days</option>
                    <option value="90">Last 90 days</option>
                </select>
                <label class="flex items-center gap-2 text-sm text-slate-700 md:col-span-2">
                    <input v-model="includeExpired" type="checkbox" class="rounded border-slate-300" />
                    Include expired / past-deadline listings
                </label>
            </div>
            <div class="mt-3 flex flex-wrap items-center gap-3">
                <select v-model="sort" class="input w-auto" aria-label="Sort">
                    <option value="relevance">Relevance</option>
                    <option value="newest">Newest</option>
                    <option value="match_score">Match score</option>
                    <option value="salary_reliable">Salary (reliable)</option>
                    <option value="posted">Posted date</option>
                </select>
                <button type="submit" class="btn-primary">Search</button>
                <button type="button" class="btn-secondary" @click="resetFilters">Reset filters</button>
                <button type="button" class="btn-secondary" @click="showSaveSearch = !showSaveSearch">Save search</button>
                <router-link to="/saved-searches" class="text-sm text-emerald-700 hover:underline">Saved searches</router-link>
            </div>

            <div v-if="showSaveSearch" class="mt-3 rounded-lg border border-slate-200 bg-slate-50 p-3">
                <p class="mb-2 text-sm font-medium text-slate-800">Save current search</p>
                <div class="flex flex-wrap items-end gap-3">
                    <div>
                        <label class="mb-1 block text-xs text-slate-600">Name</label>
                        <input v-model="saveSearchName" type="text" class="input" placeholder="e.g. Remote PHP jobs" />
                    </div>
                    <label class="flex items-center gap-2 text-sm text-slate-700">
                        <input v-model="saveSearchAlerts" type="checkbox" class="rounded border-slate-300" />
                        Enable in-app alerts
                    </label>
                    <div v-if="saveSearchAlerts">
                        <label class="mb-1 block text-xs text-slate-600">Frequency</label>
                        <select v-model.number="saveSearchFrequency" class="input">
                            <option :value="15">Every 15 min</option>
                            <option :value="60">Hourly</option>
                            <option :value="360">Every 6 hours</option>
                            <option :value="720">Every 12 hours</option>
                            <option :value="1440">Daily</option>
                        </select>
                    </div>
                    <button type="button" class="btn-primary" @click="submitSaveSearch">Save</button>
                    <button type="button" class="btn-secondary" @click="showSaveSearch = false">Cancel</button>
                </div>
                <p v-if="saveSearchError" class="mt-2 text-sm text-red-700">{{ saveSearchError }}</p>
            </div>
            <p v-if="saveSearchStatus" class="mt-2 text-sm text-emerald-700">{{ saveSearchStatus }}</p>

            <div v-if="activeFilters.length" class="mt-3 flex flex-wrap items-center gap-2">
                <span class="text-xs font-medium text-slate-600">Active filters:</span>
                <button
                    v-for="f in activeFilters"
                    :key="f.key"
                    type="button"
                    class="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-800 ring-1 ring-inset ring-emerald-200"
                    @click="clearOne(f.clear)"
                    :title="`Remove ${f.label}`"
                >
                    {{ f.label }} <span aria-hidden="true">×</span>
                </button>
            </div>
        </form>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading jobs…</p>
        </div>

        <div v-else-if="jobs.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No jobs found</p>
            <p class="mt-1 text-sm text-slate-500">
                {{ activeFilters.length ? 'Try adjusting or clearing filters to see more results.' : 'Import or create jobs to get started.' }}
            </p>
            <button v-if="activeFilters.length" type="button" class="btn-secondary mt-3" @click="resetFilters">Clear filters</button>
        </div>

        <div v-else class="space-y-4">
            <p class="text-sm text-slate-600">Showing {{ jobs.length }} of {{ total }} results</p>
            <article v-for="job in jobs" :key="job.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0 flex-1">
                        <div class="flex flex-wrap items-center gap-2">
                            <h3 class="text-base font-semibold text-slate-900">{{ job.title }}</h3>
                            <span
                                class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset"
                                :class="lifecycleClass(lifecycleStatus(job))"
                            >
                                {{ lifecycleLabel(job) }}
                            </span>
                            <span
                                class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset"
                                :class="sponsorshipClass(job.sponsorship_status)"
                            >
                                {{ sponsorshipLabel(job.sponsorship_status) }}
                            </span>
                        </div>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ job.company_name }}
                            <span v-if="job.location" class="text-slate-400"> · {{ job.location }}</span>
                            <span v-if="job.country" class="text-slate-400"> · {{ job.country }}</span>
                        </p>
                        <p class="mt-1 text-xs text-slate-500">
                            <span v-if="job.remote_type">{{ job.remote_type.replace('_', ' ') }}</span>
                            <span v-if="job.employment_type"> · {{ job.employment_type }}</span>
                            <span v-if="job.salary_min || job.salary_max">
                                · {{ job.salary_currency ?? '' }} {{ job.salary_min ?? '?' }}–{{ job.salary_max ?? '?' }}
                            </span>
                            <span v-if="job.posted_at"> · Posted {{ new Date(job.posted_at).toLocaleDateString() }}</span>
                            <span v-if="job.source?.name"> · {{ job.source.name }}</span>
                        </p>
                    </div>
                    <button
                        type="button"
                        class="shrink-0 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors"
                        :class="savedIds.has(job.id) ? 'border-emerald-300 bg-emerald-50 text-emerald-700' : 'border-slate-300 text-slate-600 hover:bg-slate-50'"
                        @click="toggleSave(job)"
                    >
                        {{ savedIds.has(job.id) ? 'Saved' : 'Save' }}
                    </button>
                </div>

                <!-- Inline Job Detail (reused expand UI): enriched with provenance, evidence, quality, match, and safe apply -->
                <div v-if="expanded === job.id" class="mt-4 border-t border-slate-100 pt-4">
                    <p v-if="detailLoading === job.id" class="text-sm text-slate-500">Loading details…</p>
                    <p v-else-if="detailError[job.id]" class="text-sm text-red-700">{{ detailError[job.id] }}</p>
                    <template v-else>
                        <div class="grid grid-cols-1 gap-4 md:grid-cols-3">
                            <section class="md:col-span-2">
                                <h4 class="text-sm font-semibold text-slate-900">Job description</h4>
                                <p v-if="detailJob(job).description" class="mt-1 whitespace-pre-line text-sm text-slate-700">{{ detailJob(job).description }}</p>
                                <p v-else class="mt-1 text-sm text-slate-500">No description provided.</p>

                                <div v-if="detailJob(job).requirements" class="mt-3">
                                    <h4 class="text-sm font-semibold text-slate-900">Requirements</h4>
                                    <p class="mt-1 whitespace-pre-line text-sm text-slate-700">{{ detailJob(job).requirements }}</p>
                                </div>

                                <div v-if="detailJob(job).required_skills?.length" class="mt-3">
                                    <h4 class="text-sm font-semibold text-slate-900">Required skills</h4>
                                    <div class="mt-1 flex flex-wrap gap-1.5">
                                        <span v-for="s in detailJob(job).required_skills" :key="`req-${s}`" class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700">{{ s }}</span>
                                    </div>
                                </div>
                                <div v-if="detailJob(job).preferred_skills?.length" class="mt-3">
                                    <h4 class="text-sm font-semibold text-slate-900">Preferred skills</h4>
                                    <div class="mt-1 flex flex-wrap gap-1.5">
                                        <span v-for="s in detailJob(job).preferred_skills" :key="`pref-${s}`" class="rounded-full bg-slate-50 px-2 py-0.5 text-xs text-slate-600 ring-1 ring-slate-200">{{ s }}</span>
                                    </div>
                                </div>
                            </section>

                            <aside class="space-y-3 text-sm">
                                <div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Details</h4>
                                    <dl class="mt-2 space-y-1 text-slate-700">
                                        <div><dt class="inline font-medium">Company:</dt> <dd class="inline">{{ detailJob(job).company_name || 'Not specified' }}</dd></div>
                                        <div><dt class="inline font-medium">Location:</dt> <dd class="inline">{{ detailJob(job).location || detailJob(job).country || 'Not specified' }}</dd></div>
                                        <div><dt class="inline font-medium">Employment:</dt> <dd class="inline">{{ detailJob(job).employment_type || 'Not specified' }}</dd></div>
                                        <div><dt class="inline font-medium">Work type:</dt> <dd class="inline">{{ detailJob(job).remote_type?.replace('_', ' ') ?? 'Not specified' }}</dd></div>
                                        <div>
                                            <dt class="inline font-medium">Salary:</dt>
                                            <dd class="inline">
                                                <span v-if="detailJob(job).salary_min || detailJob(job).salary_max">
                                                    {{ detailJob(job).salary_currency ?? '' }} {{ detailJob(job).salary_min ?? '?' }}–{{ detailJob(job).salary_max ?? '?' }}
                                                    <span v-if="detailJob(job).salary_period"> / {{ detailJob(job).salary_period }}</span>
                                                </span>
                                                <span v-else>Not specified</span>
                                            </dd>
                                        </div>
                                    </dl>
                                </div>

                                <div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Sponsorship</h4>
                                    <p class="mt-1">
                                        <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="sponsorshipClass(detailJob(job).sponsorship_status)">
                                            {{ sponsorshipLabel(detailJob(job).sponsorship_status) }}
                                        </span>
                                    </p>
                                    <p v-if="detailJob(job).sponsorship_evidence" class="mt-2 text-xs text-slate-700">
                                        <span class="font-medium">Evidence:</span> {{ detailJob(job).sponsorship_evidence }}
                                    </p>
                                    <p v-else class="mt-2 text-xs text-slate-500">No supporting evidence provided.</p>
                                </div>

                                <div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Source & provenance</h4>
                                    <p class="mt-2">
                                        <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="lifecycleClass(lifecycleStatus(detailJob(job)))">
                                            {{ lifecycleLabel(detailJob(job)) }}
                                        </span>
                                    </p>
                                    <dl class="mt-2 space-y-1 text-xs text-slate-700">
                                        <div><dt class="inline font-medium">Source:</dt> <dd class="inline">{{ detailJob(job).source?.name || 'Not specified' }}</dd></div>
                                        <div><dt class="inline font-medium">Posted:</dt> <dd class="inline">{{ formatDate(detailJob(job).posted_at) }}</dd></div>
                                        <div><dt class="inline font-medium">Expires:</dt> <dd class="inline">{{ formatDate(detailJob(job).expires_at) }}</dd></div>
                                        <div><dt class="inline font-medium">Application deadline:</dt> <dd class="inline">{{ formatDate(detailJob(job).application_deadline) }}</dd></div>
                                        <div><dt class="inline font-medium">Last seen/updated:</dt> <dd class="inline">{{ formatDateTime(detailJob(job).freshness?.last_seen_at || detailJob(job).updated_at) }}</dd></div>
                                        <div><dt class="inline font-medium">Source last successful import:</dt> <dd class="inline">{{ formatDateTime(detailJob(job).freshness?.source_last_success_at || detailJob(job).source?.last_success_at) }}</dd></div>
                                        <div><dt class="inline font-medium">Source last imported:</dt> <dd class="inline">{{ formatDateTime(detailJob(job).freshness?.source_last_imported_at || detailJob(job).source?.last_imported_at) }}</dd></div>
                                    </dl>
                                    <p v-if="lifecycleStatus(detailJob(job)) === 'expired'" class="mt-2 text-xs font-medium text-red-700">This listing is expired (based on its expiry date).</p>
                                    <p v-else-if="lifecycleStatus(detailJob(job)) === 'past_deadline'" class="mt-2 text-xs font-medium text-amber-700">This listing is past its application deadline.</p>
                                    <p v-else-if="lifecycleStatus(detailJob(job)) === 'unknown_expiry'" class="mt-2 text-xs text-slate-500">Expiry/deadline is unknown or not provided.</p>
                                    <p v-else class="mt-2 text-xs text-emerald-700">Listing appears active based on available dates.</p>
                                    <p v-if="detailJob(job).source_url" class="mt-2 break-all text-xs text-slate-600">
                                        <span class="font-medium">Original listing URL:</span> {{ detailJob(job).source_url }}
                                    </p>
                                    <p v-else class="mt-2 text-xs text-slate-500">Original listing URL not provided.</p>
                                </div>

                                <div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Data quality</h4>
                                    <p class="mt-1 text-xs text-slate-700">Status: <span class="font-medium">{{ qualityLabel(detailJob(job).data_quality) }}</span></p>
                                    <ul v-if="detailJob(job).quality_issues?.length" class="mt-1 list-disc pl-4 text-xs text-slate-600">
                                        <li v-for="issue in detailJob(job).quality_issues" :key="issue">{{ issue.replace(/_/g, ' ') }}</li>
                                    </ul>
                                    <p v-else class="mt-1 text-xs text-slate-500">No quality issues flagged.</p>
                                </div>

                                <div v-if="readinessLoading === job.id" class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Application readiness</h4>
                                    <p class="mt-1 text-xs text-slate-500">Loading readiness…</p>
                                </div>
                                <div v-else-if="readinessError[job.id]" class="rounded-lg border border-red-200 bg-red-50 p-3">
                                    <h4 class="font-semibold text-red-900">Application readiness</h4>
                                    <p class="mt-1 text-xs text-red-700">{{ readinessError[job.id] }}</p>
                                </div>
                                <div v-else-if="readinessFor(job.id)" class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Application readiness (pre-apply checklist)</h4>
                                    <p class="mt-1">
                                        <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="readinessStatusClass(readinessFor(job.id)!.readiness_status)">
                                            {{ readinessStatusLabel(readinessFor(job.id)!.readiness_status) }}
                                        </span>
                                        <span class="ml-2 text-xs text-slate-600">{{ readinessFor(job.id)!.completed_count }}/{{ readinessFor(job.id)!.total_count }} complete</span>
                                    </p>
                                    <p class="mt-1 text-xs text-slate-600">{{ readinessFor(job.id)!.summary }}</p>
                                    <div class="mt-3 space-y-2">
                                        <label v-for="item in readinessFor(job.id)!.checklist" :key="item.id" class="flex items-start gap-2 rounded-md border border-slate-200 bg-white p-2 text-xs">
                                            <input type="checkbox" class="mt-0.5 rounded border-slate-300" :checked="item.completed" @change="toggleReadinessItem(job, item)" />
                                            <div class="min-w-0 flex-1">
                                                <p class="font-medium text-slate-800">{{ item.label }}</p>
                                                <p v-if="item.reason" class="text-slate-600">{{ item.reason }}</p>
                                                <p v-if="item.evidence?.length" class="text-slate-500">{{ item.evidence.join(' ') }}</p>
                                                <a v-if="item.action_link" :href="item.action_link" class="text-emerald-700 hover:underline">Open</a>
                                            </div>
                                            <span class="rounded-full px-1.5 py-0.5 text-[10px] font-medium ring-1 ring-inset" :class="eligibilityStatusClass(item.status === 'met' ? 'met' : item.status === 'missing' ? 'missing' : item.status === 'potential_blocker' ? 'potential_blocker' : 'unknown')">
                                                {{ item.status }}
                                            </span>
                                        </label>
                                    </div>
                                    <p class="mt-2 text-[11px] text-slate-500">{{ readinessFor(job.id)!.disclaimer }}</p>
                                </div>

                                <div v-if="detailMatch(job.id)" class="rounded-lg border border-slate-200 bg-slate-50 p-3">
                                    <h4 class="font-semibold text-slate-900">Match (deterministic)</h4>
                                    <p class="mt-1 text-xs text-slate-700">Score: <span class="font-medium">{{ detailMatch(job.id)?.score ?? 0 }}%</span></p>
                                    <p v-if="detailMatch(job.id)?.eligibility_summary" class="mt-1">
                                        <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="eligibilitySummaryClass(detailMatch(job.id)?.eligibility_summary?.status || '')">
                                            {{ eligibilitySummaryLabel(detailMatch(job.id)?.eligibility_summary?.status || '') }}
                                        </span>
                                    </p>
                                    <p v-if="detailMatch(job.id)?.eligibility_summary?.reason" class="mt-1 text-xs text-slate-600">{{ detailMatch(job.id)?.eligibility_summary?.reason }}</p>
                                    <p v-else-if="detailMatch(job.id)?.eligibility" class="text-xs text-slate-600">{{ detailMatch(job.id)?.eligibility }}</p>
                                    <div v-if="detailMatch(job.id)?.matched_skills?.length" class="mt-2">
                                        <p class="text-xs font-medium text-slate-700">Matched skills</p>
                                        <div class="mt-1 flex flex-wrap gap-1">
                                            <span v-for="s in detailMatch(job.id)?.matched_skills" :key="`m-${s}`" class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs text-emerald-700 ring-1 ring-emerald-200">{{ s }}</span>
                                        </div>
                                    </div>
                                    <div v-if="detailMatch(job.id)?.missing_skills?.length" class="mt-2">
                                        <p class="text-xs font-medium text-slate-700">Missing skills / gaps</p>
                                        <div class="mt-1 flex flex-wrap gap-1">
                                            <span v-for="s in detailMatch(job.id)?.missing_skills" :key="`x-${s}`" class="rounded-full bg-red-50 px-2 py-0.5 text-xs text-red-700 ring-1 ring-red-200">{{ s }}</span>
                                        </div>
                                    </div>
                                    <div v-if="(detailMatch(job.id)?.match_quality_reasons?.length || detailMatch(job.id)?.explanation?.length)" class="mt-2">
                                        <p class="text-xs font-medium text-slate-700">Why this matches (match quality)</p>
                                        <ul class="mt-1 list-disc pl-4 text-xs text-slate-600">
                                            <li v-for="(e, i) in (detailMatch(job.id)?.match_quality_reasons?.length ? detailMatch(job.id)?.match_quality_reasons : detailMatch(job.id)?.explanation) || []" :key="`mq-${i}`">{{ e }}</li>
                                        </ul>
                                    </div>
                                    <div v-if="(detailMatch(job.id)?.eligibility_concerns?.length || detailMatch(job.id)?.warnings?.length)" class="mt-2">
                                        <p class="text-xs font-medium text-amber-800">Eligibility concerns / gaps to verify</p>
                                        <ul class="mt-1 space-y-0.5 text-xs text-amber-700">
                                            <li v-for="(w, i) in (detailMatch(job.id)?.eligibility_concerns?.length ? detailMatch(job.id)?.eligibility_concerns : detailMatch(job.id)?.warnings) || []" :key="`ec-${i}`">⚠ {{ w }}</li>
                                        </ul>
                                        <p class="mt-1 text-[11px] text-slate-500">Verified requirements and inferred signals are treated separately; unknowns are not automatic rejections.</p>
                                    </div>
                                </div>

                                <div v-if="detailMatch(job.id)?.eligibility_assessment?.length" class="rounded-lg border border-slate-200 bg-slate-50 p-3 md:col-span-2">
                                    <h4 class="font-semibold text-slate-900">Eligibility assessment (evidence-based)</h4>
                                    <p class="mt-1 text-xs text-slate-600">Statuses reflect available evidence only. “Missing” differs from “Unknown/insufficient evidence”. Potential blockers are shown only when explicitly supported.</p>
                                    <div class="mt-3 space-y-3">
                                        <div v-for="item in detailMatch(job.id)?.eligibility_assessment || []" :key="item.category" class="rounded-md border border-slate-200 bg-white p-3">
                                            <div class="flex flex-wrap items-center gap-2">
                                                <p class="text-sm font-medium text-slate-900">{{ item.label }}</p>
                                                <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="eligibilityStatusClass(item.status)">
                                                    {{ eligibilityStatusLabel(item.status) }}
                                                </span>
                                                <span v-if="item.source" class="text-xs text-slate-500">Source: {{ item.source === 'confirmed' ? 'confirmed fact' : item.source === 'inferred' ? 'inferred' : 'unknown' }}</span>
                                            </div>
                                            <div v-if="item.evidence?.length" class="mt-2">
                                                <p class="text-xs font-medium text-slate-700">Evidence</p>
                                                <ul class="mt-1 list-disc space-y-0.5 pl-4 text-xs text-slate-600">
                                                    <li v-for="(e, i) in item.evidence" :key="`e-${item.category}-${i}`">{{ e }}</li>
                                                </ul>
                                            </div>
                                            <div v-if="item.notes?.length" class="mt-2">
                                                <p class="text-xs font-medium text-slate-700">Why / notes</p>
                                                <ul class="mt-1 list-disc space-y-0.5 pl-4 text-xs text-slate-600">
                                                    <li v-for="(n, i) in item.notes" :key="`n-${item.category}-${i}`">{{ n }}</li>
                                                </ul>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </aside>
                        </div>
                    </template>
                </div>

                <div class="mt-4 flex flex-wrap items-center gap-2">
                    <button type="button" class="btn-secondary text-xs" @click="toggleDetail(job)">
                        {{ expanded === job.id ? 'Hide details' : 'View details' }}
                    </button>
                    <button type="button" class="btn-primary text-xs" @click="track(job)">Track in ApplyMate</button>
                    <!-- Safe external Apply: only http/https, opens external site in new tab; never auto-submits -->
                    <a
                        v-if="safeApplyUrl(job.id)"
                        :href="safeApplyUrl(job.id) ?? undefined"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="btn-secondary text-xs"
                        title="Opens the original external listing in a new tab"
                    >
                        Apply on external site ↗
                    </a>
                    <span v-else class="text-xs text-slate-500" :title="job.source_url ? 'External link is missing or unsafe/unavailable.' : 'No external application link provided.'">
                        External apply link unavailable
                    </span>
                </div>
            </article>

            <nav v-if="lastPage > 1" class="flex items-center justify-center gap-2 pt-2" aria-label="Pagination">
                <button type="button" class="btn-secondary text-xs" :disabled="page <= 1" @click="goToPage(page - 1)">Previous</button>
                <span class="text-sm text-slate-600">Page {{ page }} of {{ lastPage }}</span>
                <button type="button" class="btn-secondary text-xs" :disabled="page >= lastPage" @click="goToPage(page + 1)">Next</button>
            </nav>
        </div>
    </div>
</template>

<style scoped>
.input {
    border: 1px solid #cbd5e1;
    border-radius: 0.5rem;
    padding: 0.5rem 0.75rem;
    font-size: 0.875rem;
    color: #0f172a;
}
.input:focus {
    outline: none;
    border-color: #10b981;
    box-shadow: 0 0 0 1px #10b981;
}
.btn-primary {
    border-radius: 0.5rem;
    background: #10b981;
    padding: 0.5rem 0.75rem;
    font-size: 0.875rem;
    font-weight: 600;
    color: #0f172a;
}
.btn-primary:hover { background: #34d399; }
.btn-secondary {
    border-radius: 0.5rem;
    border: 1px solid #cbd5e1;
    padding: 0.5rem 0.75rem;
    font-size: 0.875rem;
    font-weight: 500;
    color: #334155;
}
.btn-secondary:hover { background: #f8fafc; }
.btn-secondary:disabled { opacity: 0.5; }
</style>
