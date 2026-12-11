<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    listJobs,
    saveJob,
    unsaveJob,
    listSavedJobs,
} from '@/services/job';
import { createApplication } from '@/services/application';
import { useRouter } from 'vue-router';
import type { Job } from '@/types/job';

const router = useRouter();

const loading = ref(true);
const error = ref('');
const jobs = ref<Job[]>([]);
const savedIds = ref<Set<number>>(new Set());
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);

// Filters
const q = ref('');
const location = ref('');
const remoteType = ref('');
const employmentType = ref('');
const sponsorship = ref('');
const sort = ref('latest');

const expanded = ref<number | null>(null);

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
        const result = await listJobs({
            q: q.value || undefined,
            location: location.value || undefined,
            remote_type: remoteType.value || undefined,
            employment_type: employmentType.value || undefined,
            sponsorship_status: sponsorship.value || undefined,
            sort: sort.value,
            page: page.value,
            per_page: 12,
        });
        jobs.value = result.data;
        lastPage.value = result.last_page;
        total.value = result.total;
    } catch {
        error.value = 'Failed to load jobs.';
    } finally {
        loading.value = false;
    }
}

function applyFilters(): void {
    page.value = 1;
    load();
}

function clearFilters(): void {
    q.value = '';
    location.value = '';
    remoteType.value = '';
    employmentType.value = '';
    sponsorship.value = '';
    sort.value = 'latest';
    page.value = 1;
    load();
}

function goTo(p: number): void {
    if (p < 1 || p > lastPage.value) return;
    page.value = p;
    load();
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
        error.value = 'Failed to update bookmark.';
    }
}

function formatSalary(job: Job): string {
    if (!job.salary_min && !job.salary_max) return '';
    const cur = job.salary_currency ?? '';
    const period = job.salary_period ? `/${job.salary_period}` : '';
    if (job.salary_min && job.salary_max) {
        return `${cur} ${job.salary_min.toLocaleString()} – ${job.salary_max.toLocaleString()}${period}`;
    }
    if (job.salary_min) return `${cur} ${job.salary_min.toLocaleString()}+${period}`;
    return `${cur} up to ${job.salary_max!.toLocaleString()}${period}`;
}

const remoteLabel: Record<string, string> = {
    remote: 'Remote',
    on_site: 'On-site',
    hybrid: 'Hybrid',
};

async function trackApplication(job: Job): Promise<void> {
    try {
        await createApplication({ job_listing_id: job.id, status: 'draft' });
        await router.push({ name: 'applications' });
    } catch (e: unknown) {
        const status = (e as { response?: { status?: number } })?.response?.status;
        if (status === 409) {
            await router.push({ name: 'applications' });
        } else {
            error.value = 'Failed to create application.';
        }
    }
}
onMounted(async () => {
    await loadSaved();
    await load();
});
</script>

<template>
    <div>
        <PageHeading
            title="Discover Jobs"
            description="Search and filter job listings. Bookmark the ones you want to apply to."
        />

        <!-- Filters -->
        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <input
                    v-model="q"
                    type="search"
                    placeholder="Keyword, company, title…"
                    class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    @keyup.enter="applyFilters"
                />
                <input
                    v-model="location"
                    type="text"
                    placeholder="Location / country"
                    class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    @keyup.enter="applyFilters"
                />
                <select v-model="remoteType" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">Any work mode</option>
                    <option value="remote">Remote</option>
                    <option value="hybrid">Hybrid</option>
                    <option value="on_site">On-site</option>
                </select>
                <select v-model="employmentType" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">Any employment type</option>
                    <option value="full-time">Full-time</option>
                    <option value="part-time">Part-time</option>
                    <option value="contract">Contract</option>
                    <option value="internship">Internship</option>
                </select>
                <select v-model="sponsorship" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">Any sponsorship</option>
                    <option value="supported">Sponsorship supported</option>
                    <option value="unavailable">No sponsorship</option>
                    <option value="unknown">Unknown</option>
                </select>
                <select v-model="sort" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="latest">Newest first</option>
                    <option value="salary_desc">Salary: high to low</option>
                    <option value="salary_asc">Salary: low to high</option>
                    <option value="deadline">Deadline soonest</option>
                </select>
                <div class="flex gap-2 sm:col-span-2 lg:col-span-2">
                    <button
                        type="button"
                        class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400"
                        @click="applyFilters"
                    >
                        Search
                    </button>
                    <button
                        type="button"
                        class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 transition-colors hover:bg-slate-50"
                        @click="clearFilters"
                    >
                        Reset
                    </button>
                </div>
            </div>
        </section>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <!-- Loading -->
        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading jobs…</p>
        </div>

        <!-- Empty -->
        <div v-else-if="jobs.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No jobs found</p>
            <p class="mt-1 text-sm text-slate-500">Try adjusting your filters.</p>
        </div>

        <!-- List -->
        <div v-else class="space-y-4">
            <div class="flex items-center justify-between text-sm text-slate-500">
                <span>{{ total }} job{{ total === 1 ? '' : 's' }} found</span>
            </div>

            <article
                v-for="job in jobs"
                :key="job.id"
                class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition-shadow hover:shadow-md"
            >
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0">
                        <h3 class="text-base font-semibold text-slate-900">{{ job.title }}</h3>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ job.company_name }}
                            <span v-if="job.location" class="text-slate-400"> · {{ job.location }}</span>
                            <span v-if="job.country" class="text-slate-400">, {{ job.country }}</span>
                        </p>
                        <div class="mt-2 flex flex-wrap gap-2 text-xs">
                            <span v-if="job.remote_type" class="rounded-full bg-slate-100 px-2 py-0.5 font-medium text-slate-600 ring-1 ring-inset ring-slate-200">
                                {{ remoteLabel[job.remote_type] ?? job.remote_type }}
                            </span>
                            <span v-if="job.employment_type" class="rounded-full bg-slate-100 px-2 py-0.5 font-medium text-slate-600 ring-1 ring-inset ring-slate-200">
                                {{ job.employment_type }}
                            </span>
                            <span
                                v-if="job.sponsorship_status !== 'unknown'"
                                class="rounded-full px-2 py-0.5 font-medium ring-1 ring-inset"
                                :class="job.sponsorship_status === 'supported'
                                    ? 'bg-emerald-50 text-emerald-700 ring-emerald-200'
                                    : 'bg-red-50 text-red-700 ring-red-200'"
                            >
                                {{ job.sponsorship_status === 'supported' ? 'Sponsorship supported' : 'No sponsorship' }}
                            </span>
                            <span v-if="formatSalary(job)" class="rounded-full bg-amber-50 px-2 py-0.5 font-medium text-amber-700 ring-1 ring-inset ring-amber-200">
                                {{ formatSalary(job) }}
                            </span>
                        </div>
                    </div>
                    <button
                        type="button"
                        class="shrink-0 rounded-md p-1.5 transition-colors"
                        :class="savedIds.has(job.id)
                            ? 'text-amber-500 hover:text-amber-600'
                            : 'text-slate-400 hover:text-slate-600'"
                        :aria-label="savedIds.has(job.id) ? 'Remove bookmark' : 'Bookmark job'"
                        @click="toggleSave(job)"
                    >
                        <svg class="h-5 w-5" fill="currentColor" viewBox="0 0 24 24" aria-hidden="true">
                            <path d="M6.75 3A1.75 1.75 0 0 0 5 4.75v15.5a.75.75 0 0 0 1.147.633L12 17.22l5.853 3.662A.75.75 0 0 0 19 20.25V4.75A1.75 1.75 0 0 0 17.25 3H6.75Z" />
                        </svg>
                    </button>
                </div>

                <div v-if="expanded === job.id" class="mt-4 border-t border-slate-100 pt-4">
                    <p class="whitespace-pre-line text-sm text-slate-700">{{ job.description }}</p>
                    <p v-if="job.requirements" class="mt-3 whitespace-pre-line text-sm text-slate-600">
                        <span class="font-medium text-slate-700">Requirements:</span> {{ job.requirements }}
                    </p>
                    <p v-if="job.application_deadline" class="mt-3 text-xs text-slate-500">
                        Apply by {{ job.application_deadline }}
                    </p>
                    <a
                        v-if="job.source_url"
                        :href="job.source_url"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="mt-3 inline-block text-sm font-medium text-emerald-600 hover:text-emerald-500"
                    >
                        View original posting →
                    </a>
                    <div class="mt-3">
                        <button
                            type="button"
                            class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 transition-colors hover:bg-emerald-400"
                            @click="trackApplication(job)"
                        >
                            Track application
                        </button>
                    </div>
                </div>

                <button
                    type="button"
                    class="mt-3 text-xs font-medium text-slate-500 hover:text-slate-700"
                    @click="expanded = expanded === job.id ? null : job.id"
                >
                    {{ expanded === job.id ? 'Hide details' : 'Show details' }}
                </button>
            </article>

            <!-- Pagination -->
            <nav v-if="lastPage > 1" class="flex items-center justify-center gap-2 pt-2">
                <button
                    type="button"
                    :disabled="page === 1"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm text-slate-700 disabled:opacity-40"
                    @click="goTo(page - 1)"
                >
                    Previous
                </button>
                <span class="text-sm text-slate-500">Page {{ page }} of {{ lastPage }}</span>
                <button
                    type="button"
                    :disabled="page === lastPage"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm text-slate-700 disabled:opacity-40"
                    @click="goTo(page + 1)"
                >
                    Next
                </button>
            </nav>
        </div>
    </div>
</template>
