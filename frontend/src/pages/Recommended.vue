<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { createApplication, listApplications } from '@/services/application';
import { listRecommendedJobs } from '@/services/job';
import type { JobFilters } from '@/services/job';
import type { Job, RecommendedJobRow } from '@/types/job';

/**
 * Recommended jobs page.
 *
 * Uses server-side scoring/filtering/sorting/pagination from the Jobs API to
 * keep results authoritative and consistent with discovery behavior.
 */
const loading = ref(true);
const error = ref('');
const rows = ref<RecommendedJobRow[]>([]);
const appliedIds = ref<Set<number>>(new Set());
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);

const q = ref('');
const company = ref('');
const location = ref('');
const country = ref('');
const remoteType = ref('');
const employmentType = ref('');
const sponsorship = ref('');
const minMatchScore = ref('0');
const publishedWithinDays = ref('');
const includeExpired = ref(false);
const usePreferences = ref(true);
const sort = ref('match_score');

function buildFilters(targetPage: number): JobFilters {
    const f: JobFilters = { page: targetPage, per_page: 15, sort: sort.value || 'match_score' };
    if (q.value.trim()) f.q = q.value.trim();
    if (company.value.trim()) f.company = company.value.trim();
    if (location.value.trim()) f.location = location.value.trim();
    if (country.value.trim()) f.country = country.value.trim();
    if (remoteType.value) f.remote_type = remoteType.value;
    if (employmentType.value.trim()) f.employment_type = employmentType.value.trim();
    if (sponsorship.value) f.sponsorship_status = sponsorship.value;
    if (publishedWithinDays.value) f.published_within_days = Number.parseInt(publishedWithinDays.value, 10);
    const min = Number.parseInt(minMatchScore.value || '0', 10);
    if (Number.isFinite(min) && min > 0) f.min_match_score = min;
    if (includeExpired.value) f.include_expired = true;
    if (usePreferences.value) f.use_preferences = true;
    return f;
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const [rec, apps] = await Promise.all([
            listRecommendedJobs(buildFilters(page.value)),
            listApplications({ per_page: 50 }).catch(() => ({ data: [] as Array<{ job_listing_id: number }>, last_page: 1, total: 0, current_page: 1 })),
        ]);
        rows.value = rec.data ?? [];
        page.value = rec.current_page ?? 1;
        lastPage.value = rec.last_page ?? 1;
        total.value = rec.total ?? 0;
        appliedIds.value = new Set((apps.data ?? []).map((a) => a.job_listing_id));
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        error.value = status === 422 ? 'Some filters are invalid. Please review your inputs.' : 'Failed to load recommendations.';
        rows.value = [];
        total.value = 0;
    } finally {
        loading.value = false;
    }
}

async function search(): Promise<void> {
    page.value = 1;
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
    minMatchScore.value = '0';
    publishedWithinDays.value = '';
    includeExpired.value = false;
    sort.value = 'match_score';
    void search();
}

async function track(job: Job): Promise<void> {
    try {
        await createApplication({ job_listing_id: job.id, status: 'draft' });
        appliedIds.value.add(job.id);
        appliedIds.value = new Set(appliedIds.value);
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        if (status === 409) {
            appliedIds.value.add(job.id);
            appliedIds.value = new Set(appliedIds.value);
        }
    }
}

function safeApplyUrl(job: Job): string | null {
    if (!job.source_url) return null;
    try {
        const u = new URL(job.source_url);
        return u.protocol === 'http:' || u.protocol === 'https:' ? job.source_url : null;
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

function sponsorshipLabel(status: string): string {
    const map: Record<string, string> = { supported: 'Sponsorship supported', unavailable: 'No sponsorship', unknown: 'Sponsorship unknown' };
    return map[status] ?? status;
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

const activeFilters = computed(() => {
    const list: { key: string; label: string; clear: () => void }[] = [];
    if (q.value.trim()) list.push({ key: 'q', label: `Search: ${q.value.trim()}`, clear: () => { q.value = ''; } });
    if (company.value.trim()) list.push({ key: 'company', label: `Company: ${company.value.trim()}`, clear: () => { company.value = ''; } });
    if (location.value.trim()) list.push({ key: 'location', label: `Location: ${location.value.trim()}`, clear: () => { location.value = ''; } });
    if (country.value.trim()) list.push({ key: 'country', label: `Country: ${country.value.trim()}`, clear: () => { country.value = ''; } });
    if (remoteType.value) list.push({ key: 'remote', label: `Work: ${remoteType.value.replace('_', ' ')}`, clear: () => { remoteType.value = ''; } });
    if (employmentType.value.trim()) list.push({ key: 'emp', label: `Type: ${employmentType.value.trim()}`, clear: () => { employmentType.value = ''; } });
    if (sponsorship.value) list.push({ key: 'sponsor', label: `Sponsorship: ${sponsorship.value}`, clear: () => { sponsorship.value = ''; } });
    if (Number.parseInt(minMatchScore.value || '0', 10) > 0) list.push({ key: 'ms', label: `Min match: ${minMatchScore.value}%`, clear: () => { minMatchScore.value = '0'; } });
    if (publishedWithinDays.value) list.push({ key: 'rec', label: `Last ${publishedWithinDays.value} days`, clear: () => { publishedWithinDays.value = ''; } });
    if (includeExpired.value) list.push({ key: 'expired', label: 'Includes expired/past deadline', clear: () => { includeExpired.value = false; } });
    if (sort.value !== 'match_score') list.push({ key: 'sort', label: `Sort: ${sort.value.replace('_', ' ')}`, clear: () => { sort.value = 'match_score'; } });
    return list;
});

async function clearOne(clear: () => void): Promise<void> {
    clear();
    await search();
}

const scoreColor = (score: number): string => {
    if (score >= 70) return 'bg-emerald-500';
    if (score >= 40) return 'bg-amber-500';
    return 'bg-slate-400';
};

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Recommended Jobs"
            description="Jobs ranked for your profile. Filters and sorting are applied on the server."
        />

        <form class="mb-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm" @submit.prevent="search">
            <div class="grid grid-cols-1 gap-3 md:grid-cols-4">
                <input v-model="q" type="text" class="input" placeholder="Keyword (title, company)" aria-label="Keyword" />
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
                <select v-model="publishedWithinDays" class="input" aria-label="Published recency">
                    <option value="">Any time</option>
                    <option value="7">Last 7 days</option>
                    <option value="14">Last 14 days</option>
                    <option value="30">Last 30 days</option>
                    <option value="90">Last 90 days</option>
                </select>
                <label class="flex items-center gap-2 text-sm text-slate-700">
                    <input v-model="usePreferences" type="checkbox" class="rounded border-slate-300" />
                    Use my saved job preferences
                </label>
                <label class="flex items-center gap-2 text-sm text-slate-700">
                    <input v-model="includeExpired" type="checkbox" class="rounded border-slate-300" />
                    Include expired / past-deadline listings
                </label>
                <div class="flex items-center gap-2 md:col-span-2">
                    <label class="text-sm text-slate-600 whitespace-nowrap">Min match</label>
                    <input v-model="minMatchScore" type="range" min="0" max="100" step="5" class="w-full" aria-label="Minimum match score" />
                    <span class="w-12 text-sm font-medium text-slate-700">{{ minMatchScore }}%</span>
                </div>
                <select v-model="sort" class="input" aria-label="Sort">
                    <option value="match_score">Match score</option>
                    <option value="relevance">Relevance</option>
                    <option value="newest">Newest</option>
                    <option value="salary_reliable">Salary (reliable)</option>
                </select>
            </div>
            <div class="mt-3 flex flex-wrap items-center gap-3">
                <button type="submit" class="btn-primary">Apply</button>
                <button type="button" class="btn-secondary" @click="resetFilters">Reset filters</button>
            </div>
            <div v-if="activeFilters.length" class="mt-3 flex flex-wrap items-center gap-2">
                <span class="text-xs font-medium text-slate-600">Active filters:</span>
                <button
                    v-for="f in activeFilters"
                    :key="f.key"
                    type="button"
                    class="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-800 ring-1 ring-inset ring-emerald-200"
                    @click="clearOne(f.clear)"
                >
                    {{ f.label }} <span aria-hidden="true">×</span>
                </button>
            </div>
        </form>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Computing recommendations…</p>
        </div>

        <div v-else-if="rows.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No recommendations found</p>
            <p class="mt-1 text-sm text-slate-500">
                {{ activeFilters.length ? 'Try adjusting or clearing filters, or lower the minimum match score.' : 'Add skills, experience, and a resume to your profile, or add more jobs.' }}
            </p>
            <button v-if="activeFilters.length" type="button" class="btn-secondary mt-3" @click="resetFilters">Clear filters</button>
        </div>

        <div v-else class="space-y-4">
            <p class="text-sm text-slate-600">Showing {{ rows.length }} of {{ total }} recommendations</p>
            <article v-for="row in rows" :key="row.job.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0">
                        <div class="flex items-center gap-2 flex-wrap">
                            <h3 class="text-base font-semibold text-slate-900">{{ row.job.title }}</h3>
                            <span class="rounded-full px-2 py-0.5 text-xs font-semibold text-white" :class="scoreColor(row.match.score)">
                                {{ row.match.score }}% match
                            </span>
                            <span class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="lifecycleClass(lifecycleStatus(row.job))">
                                {{ lifecycleLabel(row.job) }}
                            </span>
                            <span v-if="row.match.eligibility_summary" class="rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset" :class="eligibilitySummaryClass(row.match.eligibility_summary.status)">{{ eligibilitySummaryLabel(row.match.eligibility_summary.status) }}</span>
                            <span v-else-if="row.match.eligibility" class="text-xs text-slate-500">{{ row.match.eligibility }}</span>
                        </div>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ row.job.company_name }}
                            <span v-if="row.job.location" class="text-slate-400"> · {{ row.job.location }}</span>
                            <span v-if="row.job.country" class="text-slate-400"> · {{ row.job.country }}</span>
                        </p>
                        <!-- Metadata/provenance/freshness/quality (available fields only; never fabricated) -->
                        <p class="mt-1 text-xs text-slate-500">
                            <span v-if="row.job.remote_type">{{ row.job.remote_type.replace('_', ' ') }}</span>
                            <span v-if="row.job.employment_type"> · {{ row.job.employment_type }}</span>
                            <span v-if="row.job.salary_min || row.job.salary_max"> · {{ row.job.salary_currency ?? '' }} {{ row.job.salary_min ?? '?' }}–{{ row.job.salary_max ?? '?' }}</span>
                            <span> · {{ sponsorshipLabel(row.job.sponsorship_status) }}</span>
                        </p>
                        <p class="mt-1 text-xs text-slate-500">
                            Source: {{ row.job.source?.name || 'Not specified' }} · Posted: {{ formatDate(row.job.posted_at) }} · Quality: {{ qualityLabel(row.job.data_quality) }}
                            <span v-if="row.job.freshness?.source_last_success_at || row.job.source?.last_success_at"> · Source verified: {{ formatDateTime(row.job.freshness?.source_last_success_at || row.job.source?.last_success_at) }}</span>
                            <span v-else-if="row.job.freshness?.last_seen_at || row.job.updated_at"> · Last seen: {{ formatDateTime(row.job.freshness?.last_seen_at || row.job.updated_at) }}</span>
                        </p>
                        <p v-if="lifecycleStatus(row.job) === 'expired'" class="mt-1 text-xs font-medium text-red-700">Expired listing (based on expiry date).</p>
                        <p v-else-if="lifecycleStatus(row.job) === 'past_deadline'" class="mt-1 text-xs font-medium text-amber-700">Past application deadline.</p>
                        <p v-else-if="lifecycleStatus(row.job) === 'unknown_expiry'" class="mt-1 text-xs text-slate-500">Expiry/deadline: missing or unknown.</p>
                        <p v-if="row.job.sponsorship_evidence" class="mt-1 text-xs text-slate-600"><span class="font-medium">Sponsorship evidence:</span> {{ row.job.sponsorship_evidence }}</p>
                    </div>
                </div>

                <div v-if="row.match.matched_skills?.length" class="mt-3">
                    <p class="text-xs font-medium text-slate-700">Matched skills</p>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                        <span v-for="s in row.match.matched_skills" :key="s" class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200">{{ s }}</span>
                    </div>
                </div>

                <div v-if="row.match.missing_skills?.length" class="mt-3">
                    <p class="text-xs font-medium text-slate-700">Missing skills</p>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                        <span v-for="s in row.match.missing_skills" :key="s" class="rounded-full bg-red-50 px-2 py-0.5 text-xs font-medium text-red-700 ring-1 ring-inset ring-red-200">{{ s }}</span>
                    </div>
                </div>

                <div v-if="row.match.eligibility_summary" class="mt-3 rounded-md border border-slate-200 bg-white p-3">
                    <p class="text-xs font-semibold text-slate-900">Eligibility summary (evidence-based)</p>
                    <p class="mt-1 text-xs text-slate-600">{{ row.match.eligibility_summary.reason }}</p>
                </div>

                <div v-if="(row.match.match_quality_reasons?.length || row.match.explanation?.length)" class="mt-3">
                    <p class="text-xs font-medium text-slate-700">Why this matches (match quality)</p>
                    <ul class="mt-1 list-disc space-y-0.5 pl-5 text-xs text-slate-600">
                        <li v-for="(e, i) in (row.match.match_quality_reasons?.length ? row.match.match_quality_reasons : row.match.explanation)" :key="`mq-${i}`">{{ e }}</li>
                    </ul>
                </div>

                <div v-if="(row.match.eligibility_concerns?.length || row.match.warnings?.length)" class="mt-3">
                    <p class="text-xs font-medium text-amber-800">Eligibility concerns / gaps to verify</p>
                    <ul class="mt-1 space-y-0.5 text-xs text-amber-700">
                        <li v-for="(w, i) in (row.match.eligibility_concerns?.length ? row.match.eligibility_concerns : row.match.warnings)" :key="`ec-${i}`">⚠ {{ w }}</li>
                    </ul>
                    <p class="mt-1 text-[11px] text-slate-500">Verified job requirements and inferred signals are treated separately; unknowns are not automatic rejections.</p>
                </div>

                <div v-if="row.match.eligibility_assessment?.length" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-3">
                    <h4 class="text-sm font-semibold text-slate-900">Eligibility assessment</h4>
                    <p class="mt-1 text-xs text-slate-600">Evidence-based status per requirement. “Missing” is different from “Unknown/insufficient evidence”.</p>
                    <div class="mt-3 space-y-2">
                        <div v-for="item in row.match.eligibility_assessment" :key="item.category" class="rounded-md border border-slate-200 bg-white p-2.5">
                            <div class="flex flex-wrap items-center gap-2">
                                <p class="text-xs font-medium text-slate-900">{{ item.label }}</p>
                                <span class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset" :class="eligibilityStatusClass(item.status)">
                                    {{ eligibilityStatusLabel(item.status) }}
                                </span>
                                <span v-if="item.source" class="text-[11px] text-slate-500">{{ item.source === 'confirmed' ? 'confirmed' : item.source === 'inferred' ? 'inferred' : 'unknown' }}</span>
                            </div>
                            <p v-if="item.evidence?.length" class="mt-1 text-xs text-slate-600"><span class="font-medium">Evidence:</span> {{ item.evidence.join(' ') }}</p>
                            <p v-if="item.notes?.length" class="mt-1 text-xs text-slate-600"><span class="font-medium">Why:</span> {{ item.notes.join(' ') }}</p>
                        </div>
                    </div>
                </div>

                <div class="mt-4 flex flex-wrap items-center gap-2">
                    <button v-if="!appliedIds.has(row.job.id)" type="button" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 transition-colors hover:bg-emerald-400" @click="track(row.job)">Track in ApplyMate</button>
                    <span v-else class="text-xs font-medium text-slate-500">Already tracked</span>
                    <!-- Safe external Apply: only http/https, external site, no auto-submit -->
                    <a
                        v-if="safeApplyUrl(row.job)"
                        :href="safeApplyUrl(row.job) ?? undefined"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50"
                        title="Opens the original external listing in a new tab"
                    >Apply on external site ↗</a>
                    <span v-else class="text-xs text-slate-500" :title="row.job.source_url ? 'External link is missing or unsafe/unavailable.' : 'No external application link provided.'">External apply link unavailable</span>
                    <span v-if="row.job.source_url" class="max-w-full truncate text-xs text-slate-400" :title="`Original listing URL: ${row.job.source_url}`">Original: {{ row.job.source_url }}</span>
                </div>
            </article>

            <nav v-if="lastPage > 1" class="flex items-center justify-center gap-2 pt-2" aria-label="Pagination">
                <button type="button" class="btn-secondary text-xs" :disabled="page <= 1" @click="page--; load()">Previous</button>
                <span class="text-sm text-slate-600">Page {{ page }} of {{ lastPage }}</span>
                <button type="button" class="btn-secondary text-xs" :disabled="page >= lastPage" @click="page++; load()">Next</button>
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
