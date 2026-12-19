<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import { createApplication } from '@/services/application';
import {
    createEligibilityEvidence,
    getLatestEligibilityEvidence,
} from '@/services/eligibility';
import { createJob, extractJobLink, getJobDetail, getJobReadiness, listJobs, listSavedJobs, saveJob, unsaveJob } from '@/services/job';
import type { JobFilters } from '@/services/job';
import { fetchAnalysisHistory, listResumes } from '@/services/profile';
import type { Resume } from '@/types/profile';
import { createSavedSearch } from '@/services/savedSearch';
import type { StoredEligibilityAssessment } from '@/types/eligibility';
import type { EligibilityAssessmentItem, Job, JobDetailResponse, JobMatch, ReadinessAssessment, ReadinessChecklistItem } from '@/types/job';
import { safeExternalUrl } from '@/utils/url';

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
type DetailTab = 'overview' | 'match' | 'readiness' | 'evidence';
const detailTab = ref<DetailTab>('overview');
const drawerCloseButton = ref<HTMLButtonElement | null>(null);
let lastFocused: HTMLElement | null = null;
const activeJob = computed<Job | null>(() => jobs.value.find((job) => job.id === expanded.value) ?? null);
const detailCache = ref<Record<number, JobDetailResponse>>({});
const detailLoading = ref<number | null>(null);
const detailError = ref<Record<number, string>>({});

const readinessCache = ref<Record<number, ReadinessAssessment>>({});
const readinessLoading = ref<number | null>(null);
const readinessError = ref<Record<number, string>>({});

// Persisted eligibility evidence is read on demand with GET only. Creation is
// a separate, explicit user action below; opening the panel never creates one.
const evidenceCache = ref<Record<number, StoredEligibilityAssessment>>({});
const evidenceLoading = ref<number | null>(null);
const evidenceError = ref<Record<number, string>>({});
type EvidencePresence = 'unknown' | 'present' | 'absent' | 'error';
const evidencePresence = ref<Record<number, EvidencePresence>>({});

// Explicit creation state. A single in-flight guard prevents accidental
// duplicate POSTs; the backend policy remains append/latest-wins.
const createEvidenceOpen = ref<number | null>(null);
const eligibleResumes = ref<Record<number, Resume[]>>({});
const eligibleResumeLoading = ref<number | null>(null);
const eligibleResumeError = ref<Record<number, string>>({});
const selectedResumeId = ref<Record<number, number | null>>({});
const creatingEvidence = ref<number | null>(null);
const createEvidenceError = ref<Record<number, string>>({});

// Add a single job from a listing link (the backend de-duplicates by URL).
const showAddJob = ref(false);
const addJobUrl = ref('');
const addJobTitle = ref('');
const addJobCompany = ref('');
const addJobLocation = ref('');
const addJobDescription = ref('');
const addJobSaving = ref(false);
const addJobFetching = ref(false);
const addJobError = ref('');
const addJobStatus = ref('');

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
const usePreferences = ref(true);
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
    // Send booleans explicitly as true/false. The job service normalizes them
    // to the `1`/`0` wire format Laravel's boolean rule accepts, so an
    // unchecked filter is a real `0` rather than an accidentally omitted field.
    f.include_expired = includeExpired.value;
    f.use_preferences = usePreferences.value;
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

function resetAddJobForm(): void {
    addJobUrl.value = '';
    addJobTitle.value = '';
    addJobCompany.value = '';
    addJobLocation.value = '';
    addJobDescription.value = '';
    addJobError.value = '';
    addJobStatus.value = '';
}

async function fetchJobDetails(): Promise<void> {
    addJobError.value = '';
    addJobStatus.value = '';
    const link = addJobUrl.value.trim();
    if (link === '') {
        addJobError.value = 'Paste the job link first.';
        return;
    }
    addJobFetching.value = true;
    try {
        const found = await extractJobLink(link);
        if (found.title) addJobTitle.value = found.title;
        if (found.company_name) addJobCompany.value = found.company_name;
        if (found.location) addJobLocation.value = found.location;
        if (found.description) addJobDescription.value = found.description;
        const filled = [found.title && 'title', found.company_name && 'company', found.location && 'location', found.description && 'description'].filter(Boolean);
        addJobStatus.value = filled.length
            ? `Filled ${filled.join(', ')} from the page (${found.method}). Review and edit before adding.`
            : 'The page was opened but no job details were found. Fill them in manually.';
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string; reason?: string } } }).response;
        addJobError.value = `${resp?.data?.message ?? 'Could not read the job link.'}${resp?.data?.reason ? ` (${resp.data.reason})` : ''}`;
    } finally {
        addJobFetching.value = false;
    }
}

async function submitAddJob(): Promise<void> {
    addJobError.value = '';
    addJobStatus.value = '';

    const link = addJobUrl.value.trim();
    if (link !== '') {
        try {
            const parsed = new URL(link);
            if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new Error('protocol');
        } catch {
            addJobError.value = 'The job link must be a valid http or https URL.';
            return;
        }
    }
    if (addJobTitle.value.trim() === '' || addJobCompany.value.trim() === '') {
        addJobError.value = 'Job title and company are required.';
        return;
    }
    if (addJobDescription.value.trim() === '') {
        addJobError.value = 'A short description is required (the job page text is fine).';
        return;
    }

    addJobSaving.value = true;
    try {
        const { job, duplicate } = await createJob({
            source_url: link || null,
            title: addJobTitle.value.trim(),
            company_name: addJobCompany.value.trim(),
            location: addJobLocation.value.trim() || null,
            description: addJobDescription.value.trim(),
        } as Partial<Job>);
        addJobStatus.value = duplicate
            ? `That link is already saved as job #${job.id} (${job.title}).`
            : `Job #${job.id} added: ${job.title}.`;
        if (!duplicate) {
            await load();
        }
        addJobUrl.value = '';
        addJobTitle.value = '';
        addJobCompany.value = '';
        addJobLocation.value = '';
        addJobDescription.value = '';
    } catch (e: unknown) {
        const resp = (e as { response?: { status?: number; data?: { message?: string; errors?: Record<string, string[]> } } }).response;
        const first = resp?.data?.errors ? Object.values(resp.data.errors)[0]?.[0] : undefined;
        addJobError.value = first ?? resp?.data?.message ?? 'Could not add the job.';
    } finally {
        addJobSaving.value = false;
    }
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

async function ensureDetail(job: Job): Promise<void> {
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
    if (!evidencePresence.value[job.id] || evidencePresence.value[job.id] === 'error') {
        await loadStoredEvidence(job.id, { silent: true });
    }
}

async function openDetail(job: Job, tab: DetailTab = 'overview'): Promise<void> {
    lastFocused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    detailTab.value = tab;
    await ensureDetail(job);
    await nextTick();
    drawerCloseButton.value?.focus();
}

async function toggleDetail(job: Job): Promise<void> {
    if (expanded.value === job.id) {
        closeDetail();
        return;
    }
    await openDetail(job);
}

function closeDetail(): void {
    if (expanded.value === null) return;
    expanded.value = null;
    createEvidenceOpen.value = null;
    detailTab.value = 'overview';
    if (lastFocused) {
        lastFocused.focus();
        lastFocused = null;
    }
}

async function openEvidenceTab(job: Job): Promise<void> {
    await openDetail(job, 'evidence');
}

function handleDrawerKeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') closeDetail();
}

watch(expanded, (id) => {
    document.body.style.overflow = id === null ? '' : 'hidden';
    if (id === null) {
        window.removeEventListener('keydown', handleDrawerKeydown);
    } else {
        window.addEventListener('keydown', handleDrawerKeydown);
    }
});

onBeforeUnmount(() => {
    document.body.style.overflow = '';
    window.removeEventListener('keydown', handleDrawerKeydown);
});

function requestStatus(error: unknown): number | undefined {
    return (error as { response?: { status?: number } })?.response?.status;
}

function evidenceLoadMessage(status: number | undefined): string {
    if (status === 404) return 'No stored eligibility evidence is available for this job.';
    if (status === 403) return 'You do not have access to this eligibility evidence.';
    if (status === 401 || status === 419) return 'Your session expired. Sign in again to review stored evidence.';
    return 'Failed to load stored eligibility evidence.';
}

/**
 * GET-only refresh of stored evidence. `silent` allows the detail view to learn
 * whether evidence exists without opening or filling the review panel with an
 * error before the user asks to review it.
 */
async function loadStoredEvidence(
    jobId: number,
    options: { force?: boolean; silent?: boolean } = {},
): Promise<StoredEligibilityAssessment | null> {
    if (!options.force && evidenceCache.value[jobId]) {
        evidencePresence.value = { ...evidencePresence.value, [jobId]: 'present' };
        return evidenceCache.value[jobId];
    }
    if (evidenceLoading.value === jobId) return null;

    evidenceLoading.value = jobId;
    if (!options.silent) {
        evidenceError.value = { ...evidenceError.value, [jobId]: '' };
    }
    try {
        const assessment = await getLatestEligibilityEvidence(jobId);
        evidenceCache.value = { ...evidenceCache.value, [jobId]: assessment };
        evidencePresence.value = { ...evidencePresence.value, [jobId]: 'present' };
        evidenceError.value = { ...evidenceError.value, [jobId]: '' };
        return assessment;
    } catch (e: unknown) {
        const status = requestStatus(e);
        evidencePresence.value = {
            ...evidencePresence.value,
            [jobId]: status === 404 ? 'absent' : 'error',
        };
        if (!options.silent) {
            evidenceError.value = { ...evidenceError.value, [jobId]: evidenceLoadMessage(status) };
        }
        return null;
    } finally {
        evidenceLoading.value = null;
    }
}

interface AnalysisHistoryRow {
    id: number;
    resume_id: number;
    status?: string | null;
}

async function loadEligibleResumes(jobId: number): Promise<void> {
    if (eligibleResumes.value[jobId]) return;
    eligibleResumeLoading.value = jobId;
    eligibleResumeError.value = { ...eligibleResumeError.value, [jobId]: '' };
    try {
        const [resumes, analyses] = await Promise.all([listResumes(), fetchAnalysisHistory()]);
        const completedResumeIds = new Set(
            (analyses as AnalysisHistoryRow[])
                .filter((a) => a && a.status === 'completed' && Number.isFinite(Number(a.resume_id)))
                .map((a) => Number(a.resume_id)),
        );
        const eligible = (Array.isArray(resumes) ? resumes : []).filter(
            (resume) => completedResumeIds.has(resume.id),
        );
        eligibleResumes.value = { ...eligibleResumes.value, [jobId]: eligible };
        selectedResumeId.value = { ...selectedResumeId.value, [jobId]: eligible[0]?.id ?? null };
        if (eligible.length === 0) {
            eligibleResumeError.value = {
                ...eligibleResumeError.value,
                [jobId]: 'No resume with a completed analysis is available. Analyze a resume in Profile first.',
            };
        }
    } catch {
        eligibleResumes.value = { ...eligibleResumes.value, [jobId]: [] };
        selectedResumeId.value = { ...selectedResumeId.value, [jobId]: null };
        eligibleResumeError.value = {
            ...eligibleResumeError.value,
            [jobId]: 'Failed to load analyzed resumes. Try again.',
        };
    } finally {
        eligibleResumeLoading.value = null;
    }
}

async function openCreateEvidence(job: Job): Promise<void> {
    if (creatingEvidence.value === job.id) return;
    createEvidenceOpen.value = job.id;
    createEvidenceError.value = { ...createEvidenceError.value, [job.id]: '' };
    if (expanded.value !== job.id) await ensureDetail(job);
    await loadEligibleResumes(job.id);
}

function createEvidenceErrorMessage(error: unknown): string {
    const status = requestStatus(error);
    if (status === 401 || status === 419) {
        return 'Your session expired. Sign in again before creating stored evidence.';
    }
    if (status === 403 || status === 404) {
        return 'This resume or job is not available to your account.';
    }
    const message = (error as { response?: { data?: { message?: string } } })?.response?.data?.message;
    return message || 'Failed to create stored evidence. Try again.';
}

async function createStoredEvidence(job: Job): Promise<void> {
    const jobId = job.id;
    if (creatingEvidence.value === jobId) return;

    const resumeId = Number(selectedResumeId.value[jobId] ?? 0);
    const eligible = eligibleResumes.value[jobId] ?? [];
    if (!resumeId || !eligible.some((resume) => resume.id === resumeId)) {
        createEvidenceError.value = {
            ...createEvidenceError.value,
            [jobId]: 'Choose one of your analyzed resumes.',
        };
        return;
    }

    creatingEvidence.value = jobId;
    createEvidenceError.value = { ...createEvidenceError.value, [jobId]: '' };
    try {
        // Re-check immediately before POST so a stale card cannot create a
        // duplicate. The backend keeps append/latest-wins semantics; GET never
        // creates and this UI never retries automatically.
        const existing = await loadStoredEvidence(jobId, { force: true, silent: true });
        if (existing) {
            createEvidenceOpen.value = null;
            return;
        }
        if (evidencePresence.value[jobId] !== 'absent') {
            createEvidenceError.value = {
                ...createEvidenceError.value,
                [jobId]: 'Stored evidence could not be checked. Try again.',
            };
            return;
        }

        const created = await createEligibilityEvidence(jobId, resumeId);
        const reloaded = await loadStoredEvidence(jobId, { force: true, silent: true });
        if (!reloaded) {
            evidenceCache.value = { ...evidenceCache.value, [jobId]: created };
            evidencePresence.value = { ...evidencePresence.value, [jobId]: 'present' };
            evidenceError.value = {
                ...evidenceError.value,
                [jobId]: 'Evidence was created but could not be reloaded yet. Reopen the Evidence tab to refresh.',
            };
        }
        createEvidenceOpen.value = null;
    } catch (e: unknown) {
        createEvidenceError.value = {
            ...createEvidenceError.value,
            [jobId]: createEvidenceErrorMessage(e),
        };
    } finally {
        creatingEvidence.value = null;
    }
}

function storedEvidenceFor(jobId: number): StoredEligibilityAssessment | undefined {
    return evidenceCache.value[jobId];
}

function isMockEvidence(assessment: StoredEligibilityAssessment | undefined): boolean {
    if (!assessment) return false;
    const provenance = assessment.provenance;
    const analysis = assessment.resume_analysis;
    return Boolean(
        provenance?.is_mock ||
        analysis?.is_mock ||
        provenance?.generated_by_provider === 'mock' ||
        analysis?.generated_by_provider === 'mock' ||
        provenance?.analysis_mode === 'mock'
    );
}

function stringArray(values: string[] | null | undefined): string[] {
    return Array.isArray(values)
        ? values.filter((value): value is string => typeof value === 'string' && value.trim().length > 0)
        : [];
}

function evidenceItems(assessment: StoredEligibilityAssessment | undefined, statuses: string[]): EligibilityAssessmentItem[] {
    const items = assessment?.data?.eligibility_assessment;
    if (!Array.isArray(items)) return [];
    return items.filter((item) => statuses.includes(String(item.status ?? '')));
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
    if (d) return safeExternalUrl(d.apply_url);
    // Fallback: only allow obvious safe http/https URLs client-side.
    return safeExternalUrl(jobs.value.find((j) => j.id === jobId)?.source_url);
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

/** Compact metadata line: only present values, never a leading separator. */
function jobMeta(job: Job): string[] {
    const parts: string[] = [];
    if (job.remote_type) parts.push(job.remote_type.replace('_', ' '));
    if (job.employment_type) parts.push(job.employment_type);
    if (job.salary_min || job.salary_max) {
        parts.push(`${job.salary_currency ?? ''} ${job.salary_min ?? '?'}–${job.salary_max ?? '?'}`.trim());
    }
    if (job.posted_at) parts.push(`Posted ${new Date(job.posted_at).toLocaleDateString()}`);
    // The source name is redundant when it equals the company (aggregator
    // listings use the site host as company name).
    if (job.source?.name && job.source.name !== job.company_name) parts.push(job.source.name);
    return parts;
}

function qualityLabel(q: string | null | undefined): string {
    if (!q) return 'Unknown';
    return q.charAt(0).toUpperCase() + q.slice(1);
}

function companyInitials(job: Job): string {
    const name = (job.company_name ?? '').trim();
    if (!name) return '·';
    const words = name.split(/\s+/).filter(Boolean);
    const letters = words.slice(0, 2).map((word) => word[0] ?? '').join('');
    return (letters || name.slice(0, 2)).toUpperCase();
}

const AVATAR_GRADIENTS = [
    'from-emerald-500 to-teal-600',
    'from-sky-500 to-indigo-600',
    'from-amber-500 to-orange-600',
    'from-rose-500 to-pink-600',
    'from-violet-500 to-purple-600',
    'from-cyan-500 to-blue-600',
];

function avatarGradient(job: Job): string {
    const key = `${job.company_name ?? ''}${job.id}`;
    let hash = 0;
    for (let index = 0; index < key.length; index += 1) {
        hash = (hash * 31 + key.charCodeAt(index)) >>> 0;
    }
    return AVATAR_GRADIENTS[hash % AVATAR_GRADIENTS.length];
}

function jobLocationLabel(job: Job): string {
    return [job.location, job.country].filter(Boolean).join(', ');
}

function salaryLabel(job: Job): string {
    if (job.salary_min == null && job.salary_max == null) return 'Not specified';
    const currency = job.salary_currency ?? '';
    const min = job.salary_min != null ? job.salary_min.toLocaleString() : '';
    const max = job.salary_max != null ? job.salary_max.toLocaleString() : '';
    const range = min && max ? `${currency}${min}–${max}` : `${currency}${min || max}`;
    return `${range}${job.salary_period ? ` / ${job.salary_period}` : ''}`;
}

function remoteLabel(value: Job['remote_type']): string {
    if (value === 'remote') return 'Remote';
    if (value === 'hybrid') return 'Hybrid';
    if (value === 'on_site') return 'On-site';
    return '';
}

function matchScore(jobId: number | null | undefined): number | null {
    if (!jobId) return null;
    const score = detailMatch(jobId)?.score;
    return typeof score === 'number' && Number.isFinite(score) ? Math.round(score) : null;
}

function scoreStroke(score: number): string {
    if (score >= 75) return '#10b981';
    if (score >= 50) return '#f59e0b';
    return '#f43f5e';
}

function scoreTextClass(score: number): string {
    if (score >= 75) return 'text-emerald-600';
    if (score >= 50) return 'text-amber-600';
    return 'text-rose-600';
}

function scoreBarClass(score: number | null): string {
    if (score === null) return 'bg-slate-300';
    if (score >= 75) return 'bg-emerald-500';
    if (score >= 50) return 'bg-amber-500';
    return 'bg-rose-400';
}

function readinessPercent(readiness: ReadinessAssessment): number {
    return readiness.total_count > 0 ? Math.round((readiness.completed_count / readiness.total_count) * 100) : 0;
}

const activeDetailJob = computed<Job | null>(() => (activeJob.value ? detailJob(activeJob.value) : null));
const activeMatch = computed<JobMatch | null>(() => (activeJob.value ? detailMatch(activeJob.value.id) ?? null : null));
const activeReadiness = computed<ReadinessAssessment | null>(() => (activeJob.value ? readinessFor(activeJob.value.id) ?? null : null));
const activeEvidence = computed<StoredEligibilityAssessment | null>(() => (activeJob.value ? storedEvidenceFor(activeJob.value.id) ?? null : null));
const activeMatchScore = computed<number | null>(() => (activeJob.value ? matchScore(activeJob.value.id) : null));

const detailTabs = computed<Array<{ id: DetailTab; label: string; meta: string }>>(() => {
    const readiness = activeReadiness.value;
    const presence = activeJob.value ? evidencePresence.value[activeJob.value.id] : undefined;
    return [
        { id: 'overview', label: 'Overview', meta: '' },
        { id: 'match', label: 'Match & eligibility', meta: activeMatchScore.value !== null ? `${activeMatchScore.value}%` : '' },
        { id: 'readiness', label: 'Readiness', meta: readiness ? `${readiness.completed_count}/${readiness.total_count}` : '' },
        { id: 'evidence', label: 'Evidence', meta: presence === 'present' ? 'Saved' : '' },
    ];
});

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
                    <input v-model="usePreferences" type="checkbox" class="rounded border-slate-300" />
                    Use my saved job preferences
                </label>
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
                <button type="button" class="btn-secondary" @click="showAddJob = !showAddJob; if (!showAddJob) resetAddJobForm()">
                    {{ showAddJob ? 'Close add form' : 'Add job by link' }}
                </button>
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

        <form v-if="showAddJob" class="mb-4 rounded-xl border border-emerald-200 bg-emerald-50/40 p-4 shadow-sm" @submit.prevent="submitAddJob">
            <div class="flex items-start justify-between gap-3">
                <div>
                    <h2 class="text-sm font-semibold text-slate-900">Add a job from its link</h2>
                    <p class="mt-0.5 text-xs text-slate-600">
                        Paste the job listing URL and a few details. The same link is never added twice.
                    </p>
                </div>
                <button type="button" class="text-xs text-slate-500 hover:text-slate-700" @click="showAddJob = false; resetAddJobForm()">Dismiss</button>
            </div>
            <div class="mt-3 grid grid-cols-1 gap-3 md:grid-cols-2">
                <label class="text-xs font-medium text-slate-600 md:col-span-2">
                    Job link (http/https)
                    <span class="mt-1 flex gap-2">
                        <input v-model="addJobUrl" type="url" class="input min-w-0 flex-1" placeholder="https://company.example/careers/job-123" />
                        <button type="button" class="btn-secondary shrink-0" :disabled="addJobFetching || addJobSaving" @click="fetchJobDetails">
                            {{ addJobFetching ? 'Reading page…' : 'Fetch details' }}
                        </button>
                    </span>
                </label>
                <label class="text-xs font-medium text-slate-600">
                    Job title *
                    <input v-model="addJobTitle" type="text" required class="input mt-1" placeholder="Senior Laravel Developer" />
                </label>
                <label class="text-xs font-medium text-slate-600">
                    Company *
                    <input v-model="addJobCompany" type="text" required class="input mt-1" placeholder="Example Ltd." />
                </label>
                <label class="text-xs font-medium text-slate-600">
                    Location
                    <input v-model="addJobLocation" type="text" class="input mt-1" placeholder="Dhaka, Bangladesh / Remote" />
                </label>
                <label class="text-xs font-medium text-slate-600 md:col-span-2">
                    Description * <span class="font-normal text-slate-500">(paste the job text or a short summary)</span>
                    <textarea v-model="addJobDescription" rows="4" required class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"></textarea>
                </label>
            </div>
            <p v-if="addJobError" class="mt-2 text-sm text-rose-700">{{ addJobError }}</p>
            <p v-if="addJobStatus" class="mt-2 text-sm text-emerald-700">{{ addJobStatus }}</p>
            <div class="mt-3 flex flex-wrap gap-2">
                <button type="submit" class="btn-primary" :disabled="addJobSaving">{{ addJobSaving ? 'Adding…' : 'Add job' }}</button>
                <button type="button" class="btn-secondary" :disabled="addJobSaving" @click="resetAddJobForm">Clear</button>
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
                            <router-link :to="{ name: 'job-details', params: { id: job.id } }" class="text-base font-semibold text-slate-900 hover:text-emerald-700 hover:underline">
                                {{ job.title }}
                            </router-link>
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
                        <p v-if="jobMeta(job).length" class="mt-1 text-xs text-slate-500">{{ jobMeta(job).join(' · ') }}</p>
                    </div>
                    <router-link
                        :to="{ name: 'job-details', params: { id: job.id } }"
                        class="shrink-0 rounded-lg border border-slate-300 px-2.5 py-1.5 text-xs font-medium text-slate-600 transition-colors hover:bg-slate-50"
                        title="Open the dedicated job page"
                    >
                        Full page
                    </router-link>
                    <button
                        type="button"
                        class="shrink-0 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition-colors"
                        :class="savedIds.has(job.id) ? 'border-emerald-300 bg-emerald-50 text-emerald-700' : 'border-slate-300 text-slate-600 hover:bg-slate-50'"
                        @click="toggleSave(job)"
                    >
                        {{ savedIds.has(job.id) ? 'Saved' : 'Save' }}
                    </button>
                </div>

                <div class="mt-4 flex flex-wrap items-center gap-2 border-t border-slate-100 pt-3">
                    <button type="button" class="btn-primary text-xs" @click="toggleDetail(job)">View details</button>
                    <button type="button" class="btn-secondary text-xs" @click="track(job)">Track in ApplyMate</button>
                    <a
                        v-if="safeApplyUrl(job.id)"
                        :href="safeApplyUrl(job.id) ?? undefined"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="btn-secondary inline-flex items-center gap-1 text-xs"
                        title="Opens the original external listing in a new tab"
                    >
                        Apply on external site
                        <svg class="h-3 w-3" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M3.5 8.5 8.5 3.5M4.5 3.5h4v4" />
                        </svg>
                    </a>
                    <span
                        v-else
                        class="text-xs text-slate-500"
                        :title="job.source_url ? 'External link is missing or unsafe/unavailable.' : 'No external application link provided.'"
                    >
                        External apply link unavailable
                    </span>
                    <button
                        type="button"
                        class="ml-auto text-xs font-medium text-slate-500 transition-colors hover:text-emerald-700"
                        @click="openEvidenceTab(job)"
                    >
                        Stored evidence
                    </button>
                </div>
            </article>

            <nav v-if="lastPage > 1" class="flex items-center justify-center gap-2 pt-2" aria-label="Pagination">
                <button type="button" class="btn-secondary text-xs" :disabled="page <= 1" @click="goToPage(page - 1)">Previous</button>
                <span class="text-sm text-slate-600">Page {{ page }} of {{ lastPage }}</span>
                <button type="button" class="btn-secondary text-xs" :disabled="page >= lastPage" @click="goToPage(page + 1)">Next</button>
            </nav>
        </div>
        <!-- Job detail drawer: focused, tabbed presentation of one listing -->
        <Teleport to="body">
            <Transition name="job-drawer">
                <div
                    v-if="activeJob"
                    class="fixed inset-0 z-50"
                    role="dialog"
                    aria-modal="true"
                    aria-labelledby="job-drawer-title"
                >
                    <div class="absolute inset-0 bg-slate-950/45 backdrop-blur-[2px]" @click="closeDetail" />

                    <div class="absolute inset-y-0 right-0 flex w-full max-w-3xl flex-col overflow-hidden bg-slate-50 shadow-2xl sm:rounded-l-2xl">
                        <div class="h-1 w-full shrink-0 bg-gradient-to-r from-emerald-500 via-teal-500 to-cyan-500" />

                        <header class="relative shrink-0 border-b border-slate-200 bg-white px-5 pb-4 pt-5 sm:px-7">
                            <button
                                ref="drawerCloseButton"
                                type="button"
                                class="absolute right-4 top-4 rounded-full p-1.5 text-slate-400 transition hover:bg-slate-100 hover:text-slate-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-emerald-500"
                                aria-label="Close job details"
                                @click="closeDetail"
                            >
                                <svg class="h-5 w-5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                                    <path d="M6.28 5.22a.75.75 0 0 0-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 1 0 1.06 1.06L10 11.06l3.72 3.72a.75.75 0 1 0 1.06-1.06L11.06 10l3.72-3.72a.75.75 0 0 0-1.06-1.06L10 8.94 6.28 5.22Z" />
                                </svg>
                            </button>

                            <div class="flex items-start gap-4 pr-10">
                                <div
                                    class="flex h-14 w-14 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br text-lg font-bold text-white shadow-sm ring-1 ring-black/5"
                                    :class="avatarGradient(activeJob)"
                                    aria-hidden="true"
                                >
                                    {{ companyInitials(activeJob) }}
                                </div>
                                <div class="min-w-0 flex-1">
                                    <h2 id="job-drawer-title" class="text-xl font-semibold leading-tight tracking-tight text-slate-900">
                                        {{ activeJob.title }}
                                    </h2>
                                    <p class="mt-1 text-sm text-slate-600">
                                        <span class="font-medium text-slate-800">{{ activeJob.company_name }}</span>
                                        <template v-if="jobLocationLabel(activeJob)">
                                            <span class="mx-1 text-slate-300">·</span>{{ jobLocationLabel(activeJob) }}
                                        </template>
                                    </p>
                                    <div class="mt-2 flex flex-wrap items-center gap-1.5">
                                        <span
                                            class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset"
                                            :class="lifecycleClass(lifecycleStatus(activeJob))"
                                        >
                                            <span class="h-1.5 w-1.5 rounded-full bg-current opacity-70" />
                                            {{ lifecycleLabel(activeJob) }}
                                        </span>
                                        <span
                                            class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset"
                                            :class="sponsorshipClass(activeJob.sponsorship_status)"
                                        >
                                            {{ sponsorshipLabel(activeJob.sponsorship_status) }}
                                        </span>
                                        <span v-if="remoteLabel(activeJob.remote_type)" class="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600">
                                            {{ remoteLabel(activeJob.remote_type) }}
                                        </span>
                                        <span v-if="activeJob.employment_type" class="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600">
                                            {{ activeJob.employment_type }}
                                        </span>
                                    </div>
                                </div>
                            </div>

                            <div class="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-[1fr_1.5fr_1fr_1fr]">
                                <div class="rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2">
                                    <p class="text-[10px] font-semibold uppercase tracking-wider text-slate-500">Match</p>
                                    <p class="mt-0.5 text-sm font-semibold" :class="activeMatchScore !== null ? scoreTextClass(activeMatchScore) : 'text-slate-500'">
                                        {{ activeMatchScore !== null ? `${activeMatchScore}%` : '—' }}
                                    </p>
                                    <div class="mt-1.5 h-1 overflow-hidden rounded-full bg-slate-200">
                                        <div
                                            class="h-full rounded-full transition-all"
                                            :class="scoreBarClass(activeMatchScore)"
                                            :style="{ width: `${activeMatchScore ?? 0}%` }"
                                        />
                                    </div>
                                </div>
                                <div class="rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2">
                                    <p class="text-[10px] font-semibold uppercase tracking-wider text-slate-500">Salary</p>
                                    <p class="mt-0.5 truncate text-[13px] font-semibold leading-5 text-slate-900" :title="salaryLabel(activeJob)">
                                        {{ salaryLabel(activeJob) }}
                                    </p>
                                </div>
                                <div class="rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2">
                                    <p class="text-[10px] font-semibold uppercase tracking-wider text-slate-500">Posted</p>
                                    <p class="mt-0.5 text-sm font-semibold text-slate-900">{{ formatDate(activeJob.posted_at) }}</p>
                                </div>
                                <div class="rounded-xl border border-slate-200 bg-slate-50/70 px-3 py-2">
                                    <p class="text-[10px] font-semibold uppercase tracking-wider text-slate-500">Source</p>
                                    <p class="mt-0.5 truncate text-sm font-semibold text-slate-900" :title="activeJob.source?.name">
                                        {{ activeJob.source?.name || '—' }}
                                    </p>
                                </div>
                            </div>
                        </header>

                        <nav class="shrink-0 border-b border-slate-200 bg-white px-3 sm:px-5" aria-label="Job detail sections">
                            <div class="-mb-px flex gap-1 overflow-x-auto" role="tablist">
                                <button
                                    v-for="tab in detailTabs"
                                    :key="tab.id"
                                    type="button"
                                    role="tab"
                                    class="flex shrink-0 items-center gap-1.5 border-b-2 px-3 py-3 text-sm font-medium transition-colors"
                                    :class="detailTab === tab.id ? 'border-emerald-500 text-emerald-700' : 'border-transparent text-slate-500 hover:border-slate-300 hover:text-slate-800'"
                                    :aria-selected="detailTab === tab.id"
                                    @click="detailTab = tab.id"
                                >
                                    {{ tab.label }}
                                    <span
                                        v-if="tab.meta"
                                        class="rounded-full px-1.5 py-0.5 text-[10px] font-semibold"
                                        :class="detailTab === tab.id ? 'bg-emerald-100 text-emerald-700' : 'bg-slate-100 text-slate-500'"
                                    >
                                        {{ tab.meta }}
                                    </span>
                                </button>
                            </div>
                        </nav>

                        <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
                            <div v-if="detailLoading === activeJob.id" class="flex h-full items-center justify-center p-10">
                                <div class="text-center">
                                    <div class="mx-auto h-8 w-8 animate-spin rounded-full border-2 border-slate-200 border-t-emerald-500" />
                                    <p class="mt-3 text-sm text-slate-500">Loading job details…</p>
                                </div>
                            </div>
                            <div v-else-if="detailError[activeJob.id]" class="p-6">
                                <div class="rounded-xl border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700" role="alert">
                                    {{ detailError[activeJob.id] }}
                                    <button type="button" class="ml-2 font-medium underline" @click="ensureDetail(activeJob)">Retry</button>
                                </div>
                            </div>
                            <div v-else class="space-y-5 p-5 sm:p-7">
                                <!-- Overview -->
                                <template v-if="detailTab === 'overview'">
                                    <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                        <h3 class="flex items-center gap-2 text-sm font-semibold text-slate-900">
                                            <span class="flex h-7 w-7 items-center justify-center rounded-lg bg-emerald-50 text-emerald-600">
                                                <svg class="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                                                    <path fill-rule="evenodd" d="M4 4a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V4Zm3 1h6v2H7V5Zm6 4H7v2h6V9Zm-6 4h4v2H7v-2Z" clip-rule="evenodd" />
                                                </svg>
                                            </span>
                                            About this role
                                        </h3>
                                        <p v-if="activeDetailJob?.description" class="mt-3 whitespace-pre-line text-[13.5px] leading-6 text-slate-700">
                                            {{ activeDetailJob.description }}
                                        </p>
                                        <p v-else class="mt-3 text-sm text-slate-500">No description provided.</p>

                                        <div v-if="activeDetailJob?.requirements" class="mt-5 border-t border-slate-100 pt-4">
                                            <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Requirements</h4>
                                            <p class="mt-2 whitespace-pre-line text-[13.5px] leading-6 text-slate-700">{{ activeDetailJob.requirements }}</p>
                                        </div>

                                        <div v-if="activeDetailJob?.required_skills?.length" class="mt-5 border-t border-slate-100 pt-4">
                                            <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Required skills</h4>
                                            <div class="mt-2 flex flex-wrap gap-1.5">
                                                <span
                                                    v-for="skill in activeDetailJob.required_skills"
                                                    :key="`req-${skill}`"
                                                    class="rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-700"
                                                >
                                                    {{ skill }}
                                                </span>
                                            </div>
                                        </div>
                                        <div v-if="activeDetailJob?.preferred_skills?.length" class="mt-4">
                                            <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Preferred skills</h4>
                                            <div class="mt-2 flex flex-wrap gap-1.5">
                                                <span
                                                    v-for="skill in activeDetailJob.preferred_skills"
                                                    :key="`pref-${skill}`"
                                                    class="rounded-full bg-white px-2.5 py-1 text-xs font-medium text-slate-600 ring-1 ring-slate-200"
                                                >
                                                    {{ skill }}
                                                </span>
                                            </div>
                                        </div>
                                    </section>

                                    <div class="grid gap-4 sm:grid-cols-2">
                                        <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                            <h3 class="text-sm font-semibold text-slate-900">At a glance</h3>
                                            <dl class="mt-3 space-y-2.5 text-sm">
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Salary</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ salaryLabel(activeJob) }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Work type</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ remoteLabel(activeJob.remote_type) || 'Not specified' }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Employment</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ activeJob.employment_type || 'Not specified' }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Posted</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ formatDate(activeJob.posted_at) }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Deadline</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ formatDate(activeJob.application_deadline) }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Expires</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ formatDate(activeJob.expires_at) }}</dd>
                                                </div>
                                            </dl>
                                        </section>

                                        <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                            <h3 class="text-sm font-semibold text-slate-900">Source &amp; trust</h3>
                                            <dl class="mt-3 space-y-2.5 text-sm">
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Source</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ activeJob.source?.name || 'Not specified' }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Data quality</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ qualityLabel(activeJob.data_quality) }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Last seen</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ formatDateTime(activeJob.freshness?.last_seen_at || activeJob.updated_at) }}</dd>
                                                </div>
                                                <div class="flex items-start justify-between gap-3">
                                                    <dt class="text-slate-500">Source import</dt>
                                                    <dd class="text-right font-medium text-slate-900">{{ formatDateTime(activeJob.freshness?.source_last_success_at || activeJob.source?.last_success_at) }}</dd>
                                                </div>
                                            </dl>
                                            <ul v-if="activeJob.quality_issues?.length" class="mt-3 space-y-1 rounded-lg bg-amber-50 p-2.5 text-xs text-amber-800">
                                                <li v-for="issue in activeJob.quality_issues" :key="issue">• {{ issue.replace(/_/g, ' ') }}</li>
                                            </ul>
                                            <a
                                                v-if="safeExternalUrl(activeJob.source_url)"
                                                :href="safeExternalUrl(activeJob.source_url) ?? undefined"
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                class="mt-3 inline-flex items-center gap-1 text-xs font-medium text-emerald-700 hover:underline"
                                            >
                                                View original listing
                                                <svg class="h-3 w-3" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                                                    <path stroke-linecap="round" stroke-linejoin="round" d="M3.5 8.5 8.5 3.5M4.5 3.5h4v4" />
                                                </svg>
                                            </a>
                                        </section>
                                    </div>

                                    <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                        <div class="flex flex-wrap items-center justify-between gap-2">
                                            <h3 class="text-sm font-semibold text-slate-900">Sponsorship</h3>
                                            <span class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset" :class="sponsorshipClass(activeJob.sponsorship_status)">
                                                {{ sponsorshipLabel(activeJob.sponsorship_status) }}
                                            </span>
                                        </div>
                                        <p v-if="activeJob.sponsorship_evidence" class="mt-3 text-sm leading-6 text-slate-700">{{ activeJob.sponsorship_evidence }}</p>
                                        <p v-else class="mt-3 text-sm text-slate-500">No supporting evidence was provided for this listing.</p>
                                    </section>
                                </template>

                                <!-- Match & eligibility -->
                                <template v-else-if="detailTab === 'match'">
                                    <section v-if="activeMatch" class="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
                                        <div class="flex flex-col gap-5 p-5 sm:flex-row sm:items-center">
                                            <div class="relative flex h-24 w-24 shrink-0 items-center justify-center">
                                                <svg class="h-24 w-24 -rotate-90" viewBox="0 0 36 36" aria-hidden="true">
                                                    <circle cx="18" cy="18" r="15.5" fill="none" stroke="#e2e8f0" stroke-width="3.5" />
                                                    <circle
                                                        cx="18"
                                                        cy="18"
                                                        r="15.5"
                                                        fill="none"
                                                        :stroke="scoreStroke(activeMatchScore ?? 0)"
                                                        stroke-width="3.5"
                                                        stroke-linecap="round"
                                                        pathLength="100"
                                                        :stroke-dasharray="`${activeMatchScore ?? 0} 100`"
                                                    />
                                                </svg>
                                                <div class="absolute text-center">
                                                    <p class="text-xl font-bold" :class="scoreTextClass(activeMatchScore ?? 0)">{{ activeMatchScore ?? 0 }}%</p>
                                                    <p class="text-[10px] font-medium uppercase tracking-wider text-slate-400">match</p>
                                                </div>
                                            </div>
                                            <div class="min-w-0 flex-1">
                                                <div class="flex flex-wrap items-center gap-2">
                                                    <h3 class="text-sm font-semibold text-slate-900">Deterministic match score</h3>
                                                    <span
                                                        v-if="activeMatch.eligibility_summary?.status"
                                                        class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset"
                                                        :class="eligibilitySummaryClass(activeMatch.eligibility_summary.status)"
                                                    >
                                                        {{ eligibilitySummaryLabel(activeMatch.eligibility_summary.status) }}
                                                    </span>
                                                </div>
                                                <p v-if="activeMatch.eligibility_summary?.reason" class="mt-2 text-sm leading-6 text-slate-600">{{ activeMatch.eligibility_summary.reason }}</p>
                                                <p v-else-if="activeMatch.eligibility" class="mt-2 text-sm leading-6 text-slate-600">{{ activeMatch.eligibility }}</p>
                                                <p class="mt-2 text-xs text-slate-500">Calculated from your profile and this listing — not an automated decision.</p>
                                            </div>
                                        </div>

                                        <div class="grid border-t border-slate-100 sm:grid-cols-2">
                                            <div class="border-b border-slate-100 p-5 sm:border-b-0 sm:border-r">
                                                <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Matched skills</h4>
                                                <div v-if="activeMatch.matched_skills?.length" class="mt-2 flex flex-wrap gap-1.5">
                                                    <span
                                                        v-for="skill in activeMatch.matched_skills"
                                                        :key="`m-${skill}`"
                                                        class="rounded-full bg-emerald-50 px-2.5 py-1 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200"
                                                    >
                                                        {{ skill }}
                                                    </span>
                                                </div>
                                                <p v-else class="mt-2 text-sm text-slate-500">No matched skills recorded.</p>
                                            </div>
                                            <div class="p-5">
                                                <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Gaps to verify</h4>
                                                <div v-if="activeMatch.missing_skills?.length" class="mt-2 flex flex-wrap gap-1.5">
                                                    <span
                                                        v-for="skill in activeMatch.missing_skills"
                                                        :key="`x-${skill}`"
                                                        class="rounded-full bg-rose-50 px-2.5 py-1 text-xs font-medium text-rose-700 ring-1 ring-inset ring-rose-200"
                                                    >
                                                        {{ skill }}
                                                    </span>
                                                </div>
                                                <p v-else class="mt-2 text-sm text-slate-500">No skill gaps recorded.</p>
                                            </div>
                                        </div>
                                    </section>

                                    <section
                                        v-if="activeMatch?.match_quality_reasons?.length || activeMatch?.explanation?.length"
                                        class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm"
                                    >
                                        <h3 class="text-sm font-semibold text-slate-900">Why this score</h3>
                                        <ul class="mt-3 space-y-2">
                                            <li
                                                v-for="(reason, index) in (activeMatch.match_quality_reasons?.length ? activeMatch.match_quality_reasons : activeMatch.explanation) || []"
                                                :key="`mq-${index}`"
                                                class="flex gap-2 text-sm leading-6 text-slate-600"
                                            >
                                                <span class="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-400" />
                                                <span>{{ reason }}</span>
                                            </li>
                                        </ul>
                                    </section>

                                    <section
                                        v-if="activeMatch?.eligibility_concerns?.length || activeMatch?.warnings?.length"
                                        class="rounded-2xl border border-amber-200 bg-amber-50/60 p-5"
                                    >
                                        <h3 class="text-sm font-semibold text-amber-900">Eligibility concerns to verify</h3>
                                        <ul class="mt-3 space-y-2">
                                            <li
                                                v-for="(concern, index) in (activeMatch.eligibility_concerns?.length ? activeMatch.eligibility_concerns : activeMatch.warnings) || []"
                                                :key="`ec-${index}`"
                                                class="flex gap-2 text-sm leading-6 text-amber-800"
                                            >
                                                <span class="mt-0.5 shrink-0 font-semibold">!</span>
                                                <span>{{ concern }}</span>
                                            </li>
                                        </ul>
                                        <p class="mt-3 text-xs text-amber-700">Verified requirements and inferred signals are treated separately; unknowns are not automatic rejections.</p>
                                    </section>

                                    <section v-if="activeMatch?.eligibility_assessment?.length" class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                        <div class="flex flex-wrap items-center justify-between gap-2">
                                            <h3 class="text-sm font-semibold text-slate-900">Requirement-by-requirement</h3>
                                            <span class="text-xs text-slate-500">Evidence-based</span>
                                        </div>
                                        <p class="mt-1 text-xs text-slate-500">“Missing” means evidence shows it is not met; “Unknown” means there is not enough evidence.</p>
                                        <div class="mt-4 space-y-3">
                                            <article
                                                v-for="item in activeMatch.eligibility_assessment"
                                                :key="item.category"
                                                class="rounded-xl border border-slate-200 bg-slate-50/70 p-3.5"
                                            >
                                                <div class="flex flex-wrap items-center gap-2">
                                                    <p class="text-sm font-medium text-slate-900">{{ item.label }}</p>
                                                    <span class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset" :class="eligibilityStatusClass(item.status)">
                                                        {{ eligibilityStatusLabel(item.status) }}
                                                    </span>
                                                    <span v-if="item.source" class="text-[11px] text-slate-500">
                                                        {{ item.source === 'confirmed' ? 'Confirmed fact' : item.source === 'inferred' ? 'Inferred' : 'Unknown source' }}
                                                    </span>
                                                </div>
                                                <ul v-if="item.evidence?.length" class="mt-2 space-y-1 text-xs leading-5 text-slate-600">
                                                    <li v-for="(evidence, index) in item.evidence" :key="`e-${item.category}-${index}`">• {{ evidence }}</li>
                                                </ul>
                                                <ul v-if="item.notes?.length" class="mt-1.5 space-y-1 text-xs leading-5 text-slate-500">
                                                    <li v-for="(note, index) in item.notes" :key="`n-${item.category}-${index}`">{{ note }}</li>
                                                </ul>
                                            </article>
                                        </div>
                                    </section>

                                    <section v-if="!activeMatch" class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center">
                                        <p class="text-sm font-medium text-slate-900">No match analysis yet</p>
                                        <p class="mt-1 text-sm text-slate-500">Add your skills and preferences to see how this role compares.</p>
                                    </section>
                                </template>

                                <!-- Readiness -->
                                <template v-else-if="detailTab === 'readiness'">
                                    <div v-if="readinessLoading === activeJob.id" class="flex items-center justify-center rounded-2xl border border-slate-200 bg-white p-10">
                                        <div class="h-7 w-7 animate-spin rounded-full border-2 border-slate-200 border-t-emerald-500" />
                                    </div>
                                    <div v-else-if="readinessError[activeJob.id]" class="rounded-2xl border border-rose-200 bg-rose-50 p-5 text-sm text-rose-700" role="alert">
                                        {{ readinessError[activeJob.id] }}
                                    </div>
                                    <template v-else-if="activeReadiness">
                                        <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                            <div class="flex flex-wrap items-start justify-between gap-3">
                                                <div>
                                                    <h3 class="text-sm font-semibold text-slate-900">Application readiness</h3>
                                                    <p class="mt-1 text-sm leading-6 text-slate-500">{{ activeReadiness.summary }}</p>
                                                </div>
                                                <span class="rounded-full px-2.5 py-1 text-[11px] font-medium ring-1 ring-inset" :class="readinessStatusClass(activeReadiness.readiness_status)">
                                                    {{ readinessStatusLabel(activeReadiness.readiness_status) }}
                                                </span>
                                            </div>
                                            <div class="mt-4">
                                                <div class="flex items-center justify-between text-xs font-medium text-slate-500">
                                                    <span>{{ activeReadiness.completed_count }} of {{ activeReadiness.total_count }} complete</span>
                                                    <span>{{ readinessPercent(activeReadiness) }}%</span>
                                                </div>
                                                <div class="mt-1.5 h-2 overflow-hidden rounded-full bg-slate-100">
                                                    <div
                                                        class="h-full rounded-full bg-gradient-to-r from-emerald-500 to-teal-500 transition-all"
                                                        :style="{ width: `${readinessPercent(activeReadiness)}%` }"
                                                    />
                                                </div>
                                            </div>
                                        </section>

                                        <section class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                            <h3 class="text-sm font-semibold text-slate-900">Pre-apply checklist</h3>
                                            <div class="mt-3 space-y-2">
                                                <label
                                                    v-for="item in activeReadiness.checklist"
                                                    :key="item.id"
                                                    class="flex cursor-pointer items-start gap-3 rounded-xl border border-slate-200 p-3 transition hover:border-emerald-200 hover:bg-emerald-50/30"
                                                >
                                                    <input
                                                        type="checkbox"
                                                        class="mt-0.5 h-4 w-4 rounded border-slate-300 accent-emerald-600 focus:ring-emerald-500"
                                                        :checked="item.completed"
                                                        @change="toggleReadinessItem(activeJob, item)"
                                                    />
                                                    <div class="min-w-0 flex-1">
                                                        <p class="text-sm font-medium" :class="item.completed ? 'text-slate-400 line-through' : 'text-slate-800'">{{ item.label }}</p>
                                                        <p v-if="item.reason" class="mt-0.5 text-xs leading-5 text-slate-500">{{ item.reason }}</p>
                                                        <p v-if="item.evidence?.length" class="mt-0.5 text-xs leading-5 text-slate-400">{{ item.evidence.join(' ') }}</p>
                                                        <a v-if="item.action_link" :href="item.action_link" class="mt-1 inline-block text-xs font-medium text-emerald-700 hover:underline">Open</a>
                                                    </div>
                                                    <span
                                                        class="shrink-0 rounded-full px-1.5 py-0.5 text-[10px] font-medium ring-1 ring-inset"
                                                        :class="eligibilityStatusClass(item.status === 'met' ? 'met' : item.status === 'missing' ? 'missing' : item.status === 'potential_blocker' ? 'potential_blocker' : 'unknown')"
                                                    >
                                                        {{ item.status }}
                                                    </span>
                                                </label>
                                            </div>
                                            <p class="mt-3 text-[11px] leading-5 text-slate-500">{{ activeReadiness.disclaimer }}</p>
                                        </section>
                                    </template>
                                    <section v-else class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center">
                                        <p class="text-sm font-medium text-slate-900">No readiness checklist yet</p>
                                        <p class="mt-1 text-sm text-slate-500">Track this job as an application to build a pre-apply checklist.</p>
                                        <button type="button" class="btn-primary mt-3 text-xs" @click="track(activeJob)">Track in ApplyMate</button>
                                    </section>
                                </template>

                                <!-- Evidence -->
                                <template v-else-if="detailTab === 'evidence'">
                                    <div v-if="evidenceLoading === activeJob.id" class="flex items-center justify-center rounded-2xl border border-slate-200 bg-white p-10">
                                        <div class="h-7 w-7 animate-spin rounded-full border-2 border-slate-200 border-t-emerald-500" />
                                    </div>
                                    <div v-else-if="evidenceError[activeJob.id]" class="rounded-2xl border border-rose-200 bg-rose-50 p-5 text-sm text-rose-700" role="alert">
                                        {{ evidenceError[activeJob.id] }}
                                    </div>
                                    <template v-else-if="activeEvidence">
                                        <section class="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
                                            <div class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 p-5">
                                                <div>
                                                    <h3 class="text-sm font-semibold text-slate-900">Stored eligibility evidence</h3>
                                                    <p class="mt-1 text-xs text-slate-500">Read-only snapshot · updated {{ formatDateTime(activeEvidence.updated_at) }}</p>
                                                </div>
                                                <div class="flex items-center gap-2">
                                                    <span class="rounded-full px-2.5 py-1 text-[11px] font-medium ring-1 ring-inset" :class="eligibilitySummaryClass(activeEvidence.status)">
                                                        {{ eligibilitySummaryLabel(activeEvidence.status) }}
                                                    </span>
                                                    <span class="rounded-full bg-slate-100 px-2.5 py-1 text-[11px] font-semibold text-slate-700">Score {{ activeEvidence.score ?? 0 }}%</span>
                                                </div>
                                            </div>
                                            <div class="p-5">
                                                <p v-if="activeEvidence.data?.eligibility_summary?.reason" class="text-sm leading-6 text-slate-600">
                                                    {{ activeEvidence.data.eligibility_summary.reason }}
                                                </p>
                                                <p class="mt-2 text-xs text-slate-500">
                                                    Resume: {{ activeEvidence.resume?.original_name || `Resume #${activeEvidence.resume_id ?? 'unknown'}` }}
                                                </p>
                                                <p v-if="isMockEvidence(activeEvidence)" class="mt-3 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">
                                                    Mock-generated assessment. No external AI was used; verify every qualification before use.
                                                </p>
                                            </div>
                                            <div class="grid border-t border-slate-100 sm:grid-cols-3">
                                                <div class="border-b border-slate-100 p-4 sm:border-b-0 sm:border-r">
                                                    <h4 class="text-xs font-semibold uppercase tracking-wider text-emerald-700">Matched</h4>
                                                    <div v-if="stringArray(activeEvidence.data?.matched_skills).length" class="mt-2 flex flex-wrap gap-1">
                                                        <span
                                                            v-for="skill in stringArray(activeEvidence.data?.matched_skills)"
                                                            :key="`stored-match-${skill}`"
                                                            class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs text-emerald-700 ring-1 ring-inset ring-emerald-200"
                                                        >
                                                            {{ skill }}
                                                        </span>
                                                    </div>
                                                    <ul v-if="evidenceItems(activeEvidence, ['met']).length" class="mt-2 space-y-1 text-xs leading-5 text-slate-600">
                                                        <li v-for="item in evidenceItems(activeEvidence, ['met'])" :key="`stored-met-${item.category}`">
                                                            {{ item.label }} <span v-if="item.source" class="text-slate-500">({{ item.source }})</span>
                                                        </li>
                                                    </ul>
                                                    <p v-if="!stringArray(activeEvidence.data?.matched_skills).length && !evidenceItems(activeEvidence, ['met']).length" class="mt-2 text-xs text-slate-500">
                                                        No matched qualifications recorded.
                                                    </p>
                                                </div>
                                                <div class="border-b border-slate-100 p-4 sm:border-b-0 sm:border-r">
                                                    <h4 class="text-xs font-semibold uppercase tracking-wider text-rose-700">Missing</h4>
                                                    <div v-if="stringArray(activeEvidence.data?.missing_skills).length" class="mt-2 flex flex-wrap gap-1">
                                                        <span
                                                            v-for="skill in stringArray(activeEvidence.data?.missing_skills)"
                                                            :key="`stored-missing-${skill}`"
                                                            class="rounded-full bg-rose-50 px-2 py-0.5 text-xs text-rose-700 ring-1 ring-inset ring-rose-200"
                                                        >
                                                            {{ skill }}
                                                        </span>
                                                    </div>
                                                    <ul v-if="evidenceItems(activeEvidence, ['missing']).length" class="mt-2 space-y-1 text-xs leading-5 text-slate-600">
                                                        <li v-for="item in evidenceItems(activeEvidence, ['missing'])" :key="`stored-missing-item-${item.category}`">{{ item.label }}</li>
                                                    </ul>
                                                    <p v-if="!stringArray(activeEvidence.data?.missing_skills).length && !evidenceItems(activeEvidence, ['missing']).length" class="mt-2 text-xs text-slate-500">
                                                        No missing requirements recorded.
                                                    </p>
                                                </div>
                                                <div class="p-4">
                                                    <h4 class="text-xs font-semibold uppercase tracking-wider text-slate-500">Unverified</h4>
                                                    <ul v-if="evidenceItems(activeEvidence, ['unknown']).length" class="mt-2 space-y-1 text-xs leading-5 text-slate-600">
                                                        <li v-for="item in evidenceItems(activeEvidence, ['unknown'])" :key="`stored-unknown-${item.category}`">{{ item.label }}</li>
                                                    </ul>
                                                    <p v-else class="mt-2 text-xs text-slate-500">No unverified qualifications recorded.</p>
                                                    <p class="mt-2 text-[11px] leading-5 text-slate-500">Unverified items are not confirmed and are not automatic rejections.</p>
                                                </div>
                                            </div>
                                        </section>

                                        <section v-if="activeEvidence.data?.eligibility_assessment?.length" class="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                                            <h3 class="text-sm font-semibold text-slate-900">Supporting evidence by requirement</h3>
                                            <p class="mt-1 text-[11px] leading-5 text-slate-500">Each status below is derived only from the stored snapshot. “Inferred” is not a confirmed fact.</p>
                                            <div class="mt-3 space-y-2">
                                                <article
                                                    v-for="item in activeEvidence.data.eligibility_assessment"
                                                    :key="`stored-support-${item.category}`"
                                                    class="rounded-xl border border-slate-200 bg-slate-50/70 p-3"
                                                >
                                                    <div class="flex flex-wrap items-center gap-2">
                                                        <p class="text-xs font-medium text-slate-900">{{ item.label }}</p>
                                                        <span class="rounded-full px-2 py-0.5 text-[11px] font-medium ring-1 ring-inset" :class="eligibilityStatusClass(item.status)">
                                                            {{ eligibilityStatusLabel(item.status) }}
                                                        </span>
                                                        <span v-if="item.source" class="text-[11px] text-slate-500">Source: {{ item.source }}</span>
                                                    </div>
                                                    <ul v-if="item.evidence?.length" class="mt-1 space-y-0.5 text-xs leading-5 text-slate-600">
                                                        <li v-for="(evidence, index) in item.evidence" :key="`stored-e-${item.category}-${index}`">• {{ evidence }}</li>
                                                    </ul>
                                                    <ul v-if="item.notes?.length" class="mt-1 space-y-0.5 text-xs leading-5 text-slate-500">
                                                        <li v-for="(note, index) in item.notes" :key="`stored-n-${item.category}-${index}`">{{ note }}</li>
                                                    </ul>
                                                </article>
                                            </div>
                                        </section>

                                        <details class="rounded-2xl border border-slate-200 bg-white p-4">
                                            <summary class="cursor-pointer text-sm font-medium text-slate-800">Technical details</summary>
                                            <dl class="mt-3 grid gap-2 text-xs text-slate-600 sm:grid-cols-2">
                                                <div><dt class="font-medium text-slate-700">Assessment</dt><dd>#{{ activeEvidence.id }} · {{ activeEvidence.status }}</dd></div>
                                                <div><dt class="font-medium text-slate-700">Resume analysis</dt><dd>#{{ activeEvidence.resume_analysis_id ?? 'unknown' }}<span v-if="activeEvidence.resume_analysis?.status"> · {{ activeEvidence.resume_analysis.status }}</span></dd></div>
                                                <div><dt class="font-medium text-slate-700">Provider</dt><dd>{{ activeEvidence.provenance?.generated_by_provider || activeEvidence.resume_analysis?.generated_by_provider || 'Not recorded' }}<span v-if="activeEvidence.provenance?.generated_by_model || activeEvidence.resume_analysis?.generated_by_model"> ({{ activeEvidence.provenance?.generated_by_model || activeEvidence.resume_analysis?.generated_by_model }})</span></dd></div>
                                                <div><dt class="font-medium text-slate-700">Created</dt><dd>{{ formatDateTime(activeEvidence.created_at) }}</dd></div>
                                                <div v-if="activeEvidence.provenance?.evidence_policy"><dt class="font-medium text-slate-700">Evidence policy</dt><dd>{{ activeEvidence.provenance.evidence_policy }}</dd></div>
                                                <div v-if="activeEvidence.provenance?.analysis_mode"><dt class="font-medium text-slate-700">Analysis mode</dt><dd>{{ activeEvidence.provenance.analysis_mode }}</dd></div>
                                            </dl>
                                            <p class="mt-3 text-[11px] leading-5 text-slate-500">Read-only snapshot. Missing or unverified requirements are not confirmed qualifications. This panel never submits an application.</p>
                                        </details>
                                    </template>
                                    <template v-else>
                                        <div v-if="evidencePresence[activeJob.id] === 'error'" class="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-800">
                                            Stored evidence could not be checked.
                                            <button type="button" class="font-medium underline" @click="loadStoredEvidence(activeJob.id, { force: true })">Retry</button>
                                        </div>
                                        <section v-else class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center">
                                            <div class="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-emerald-50 text-emerald-600">
                                                <svg class="h-6 w-6" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                                                    <path fill-rule="evenodd" d="M10 18a8 8 0 1 0 0-16 8 8 0 0 0 0 16Zm3.857-9.809a.75.75 0 0 0-1.214-.882l-3.483 4.79-1.88-1.88a.75.75 0 1 0-1.06 1.061l2.5 2.5a.75.75 0 0 0 1.137-.089l4-5.5Z" clip-rule="evenodd" />
                                                </svg>
                                            </div>
                                            <p class="mt-3 text-sm font-semibold text-slate-900">No stored evidence yet</p>
                                            <p class="mx-auto mt-1 max-w-md text-sm leading-6 text-slate-500">
                                                Create a one-time, read-only eligibility snapshot from one of your analyzed resumes.
                                            </p>
                                            <button type="button" class="btn-primary mt-4 text-xs" @click="openCreateEvidence(activeJob)">
                                                Create stored evidence
                                            </button>
                                        </section>
                                    </template>

                                    <section v-if="createEvidenceOpen === activeJob.id" class="rounded-2xl border border-emerald-200 bg-white p-5" aria-live="polite">
                                        <div class="flex flex-wrap items-start justify-between gap-3">
                                            <div>
                                                <h4 class="text-sm font-semibold text-slate-900">Create stored eligibility evidence</h4>
                                                <p class="mt-0.5 text-xs leading-5 text-slate-600">
                                                    Explicit, one-time action. Choose one of your own resumes with a completed analysis; nothing is created until you confirm.
                                                </p>
                                            </div>
                                            <button
                                                type="button"
                                                class="text-xs text-emerald-700 hover:underline"
                                                :disabled="creatingEvidence === activeJob.id"
                                                @click="createEvidenceOpen = null"
                                            >
                                                Cancel
                                            </button>
                                        </div>

                                        <p v-if="eligibleResumeLoading === activeJob.id" class="mt-3 text-sm text-slate-500">Loading analyzed resumes…</p>
                                        <template v-else-if="eligibleResumes[activeJob.id]?.length">
                                            <label class="mt-3 block text-xs font-medium text-slate-700" :for="`evidence-resume-${activeJob.id}`">
                                                Analyzed resume
                                            </label>
                                            <select
                                                :id="`evidence-resume-${activeJob.id}`"
                                                v-model.number="selectedResumeId[activeJob.id]"
                                                class="input mt-1 w-full max-w-md"
                                                :disabled="creatingEvidence === activeJob.id"
                                            >
                                                <option v-for="resume in eligibleResumes[activeJob.id]" :key="resume.id" :value="resume.id">
                                                    {{ resume.original_name }} · #{{ resume.id }}
                                                </option>
                                            </select>
                                            <div class="mt-3 flex flex-wrap items-center gap-2">
                                                <button
                                                    type="button"
                                                    class="btn-primary text-xs"
                                                    :disabled="creatingEvidence === activeJob.id"
                                                    :aria-busy="creatingEvidence === activeJob.id"
                                                    @click="createStoredEvidence(activeJob)"
                                                >
                                                    {{ creatingEvidence === activeJob.id ? 'Creating stored evidence…' : 'Create stored evidence' }}
                                                </button>
                                                <span class="text-[11px] text-slate-500">The review panel stays read-only and will reload the persisted record after creation.</span>
                                            </div>
                                        </template>
                                        <p v-else-if="eligibleResumeError[activeJob.id]" class="mt-3 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800" role="alert">
                                            {{ eligibleResumeError[activeJob.id] }}
                                        </p>
                                        <p v-else class="mt-3 text-xs text-slate-600">No analyzed resume is available for this account.</p>

                                        <p v-if="createEvidenceError[activeJob.id]" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700" role="alert">
                                            {{ createEvidenceError[activeJob.id] }}
                                        </p>
                                        <router-link to="/profile" class="mt-3 inline-block text-xs text-emerald-700 hover:underline">
                                            Manage resumes in Profile
                                        </router-link>
                                    </section>
                                </template>
                            </div>
                        </div>

                        <footer class="shrink-0 border-t border-slate-200 bg-white px-5 py-3 sm:px-7">
                            <div class="flex flex-wrap items-center gap-2">
                                <a
                                    v-if="safeApplyUrl(activeJob.id)"
                                    :href="safeApplyUrl(activeJob.id) ?? undefined"
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    class="btn-primary inline-flex items-center gap-1 text-xs"
                                >
                                    Apply on external site
                                    <svg class="h-3 w-3" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                                        <path stroke-linecap="round" stroke-linejoin="round" d="M3.5 8.5 8.5 3.5M4.5 3.5h4v4" />
                                    </svg>
                                </a>
                                <span v-else class="text-xs text-slate-500">External apply link unavailable</span>
                                <button type="button" class="btn-secondary text-xs" @click="track(activeJob)">Track in ApplyMate</button>
                                <button
                                    type="button"
                                    class="btn-secondary text-xs"
                                    :class="savedIds.has(activeJob.id) ? 'border-emerald-300 bg-emerald-50 text-emerald-700' : ''"
                                    @click="toggleSave(activeJob)"
                                >
                                    {{ savedIds.has(activeJob.id) ? 'Saved' : 'Save' }}
                                </button>
                                <router-link
                                    :to="{ name: 'job-details', params: { id: activeJob.id } }"
                                    class="btn-secondary ml-auto inline-flex items-center gap-1 text-xs"
                                    @click="closeDetail"
                                >
                                    Open full page
                                    <svg class="h-3 w-3" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                                        <path stroke-linecap="round" stroke-linejoin="round" d="M3.5 8.5 8.5 3.5M4.5 3.5h4v4" />
                                    </svg>
                                </router-link>
                            </div>
                        </footer>
                    </div>
                </div>
            </Transition>
        </Teleport>
    </div>
</template>

<style scoped>
/* Slide-over job detail drawer */
.job-drawer-enter-active,
.job-drawer-leave-active {
    transition: opacity 0.2s ease;
}
.job-drawer-enter-active > div:last-child,
.job-drawer-leave-active > div:last-child {
    transition: transform 0.3s cubic-bezier(0.32, 0.72, 0, 1);
}
.job-drawer-enter-from,
.job-drawer-leave-to {
    opacity: 0;
}
.job-drawer-enter-from > div:last-child,
.job-drawer-leave-to > div:last-child {
    transform: translateX(100%);
}
@media (prefers-reduced-motion: reduce) {
    .job-drawer-enter-active,
    .job-drawer-leave-active,
    .job-drawer-enter-active > div:last-child,
    .job-drawer-leave-active > div:last-child {
        transition: none;
    }
}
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
