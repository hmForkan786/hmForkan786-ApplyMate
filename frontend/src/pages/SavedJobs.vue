<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import { listSavedJobs, unsaveJob } from '@/services/job';
import type { Job } from '@/types/job';

/**
 * Dedicated Saved Jobs page.
 *
 * Bookmarks are created only from Discover Jobs. This page is read/remove-only:
 * it reuses the existing owner-scoped /jobs/saved API and never creates an
 * application, sends e-mail or changes another user's bookmarks.
 */
const router = useRouter();
const loading = ref(true);
const error = ref('');
const status = ref('');
const jobs = ref<Job[]>([]);
const search = ref('');
const remoteType = ref('');

const filteredJobs = computed<Job[]>(() => {
    const term = search.value.trim().toLowerCase();
    return jobs.value.filter((job) => {
        const matchesTerm = !term || [
            job.title,
            job.company_name,
            job.location,
            job.country,
            job.source?.name,
        ].some((value) => String(value ?? '').toLowerCase().includes(term));
        const matchesRemote = !remoteType.value || job.remote_type === remoteType.value;

        return matchesTerm && matchesRemote;
    });
});

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        jobs.value = await listSavedJobs();
    } catch {
        jobs.value = [];
        error.value = 'Failed to load saved jobs. Please try again.';
    } finally {
        loading.value = false;
    }
}

function errorMessage(e: unknown): string {
    const data = (e as { response?: { data?: { message?: string } } })?.response?.data;
    return data?.message || 'Failed to remove the bookmark.';
}

async function removeBookmark(job: Job): Promise<void> {
    status.value = '';
    error.value = '';
    if (!window.confirm(`Remove "${job.title}" from saved jobs? This does not change any application.`)) return;

    try {
        await unsaveJob(job.id);
        jobs.value = jobs.value.filter((saved) => saved.id !== job.id);
        status.value = `Removed "${job.title}" from saved jobs.`;
    } catch (e: unknown) {
        error.value = errorMessage(e);
    }
}

function openDetails(job: Job): void {
    void router.push({ name: 'job-details', params: { id: job.id } });
}

function locationLabel(job: Job): string {
    const parts = [job.location, job.country].filter((value): value is string => Boolean(value));
    return parts.length > 0 ? parts.join(', ') : 'Location not provided';
}

function remoteLabel(job: Job): string {
    if (job.remote_type === 'remote') return 'Remote';
    if (job.remote_type === 'hybrid') return 'Hybrid';
    if (job.remote_type === 'on_site') return 'On-site';
    return 'Work arrangement not provided';
}

function salaryLabel(job: Job): string {
    if (job.salary_min === null && job.salary_max === null) return '';
    const currency = job.salary_currency ?? '';
    const period = job.salary_period ? ` / ${job.salary_period}` : '';
    const min = job.salary_min !== null ? `${currency}${job.salary_min.toLocaleString()}` : '';
    const max = job.salary_max !== null ? `${currency}${job.salary_max.toLocaleString()}` : '';
    const range = min && max ? `${min}–${max}` : min || max;
    return `${range}${period}`;
}

function postedLabel(job: Job): string {
    if (!job.posted_at) return 'Posting date not provided';
    const parsed = new Date(job.posted_at);
    return Number.isNaN(parsed.getTime()) ? 'Posting date not provided' : parsed.toLocaleDateString();
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Saved Jobs"
            description="Revisit roles you bookmarked from Discover Jobs. Removing a bookmark here never changes an application or sends anything."
        />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="status" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-800" role="status">{{ status }}</p>

        <div class="mb-4 grid gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm sm:grid-cols-2">
            <label class="block text-sm">
                <span class="mb-1 block font-medium text-slate-700">Search saved jobs</span>
                <input
                    v-model="search"
                    type="search"
                    class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    placeholder="Title, company, location or source"
                />
            </label>
            <label class="block text-sm">
                <span class="mb-1 block font-medium text-slate-700">Work arrangement</span>
                <select v-model="remoteType" class="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                    <option value="">All arrangements</option>
                    <option value="remote">Remote</option>
                    <option value="hybrid">Hybrid</option>
                    <option value="on_site">On-site</option>
                </select>
            </label>
        </div>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading saved jobs…</p>
        </div>

        <div v-else-if="jobs.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No saved jobs yet</p>
            <p class="mt-1 text-sm text-slate-500">Use “Save” on a job in Discover Jobs to keep it here.</p>
            <router-link to="/jobs" class="btn-primary mt-3 inline-block">Browse jobs</router-link>
        </div>

        <div v-else-if="filteredJobs.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No saved jobs match these filters</p>
            <p class="mt-1 text-sm text-slate-500">Clear the search or work arrangement filter to see all bookmarks.</p>
        </div>

        <div v-else class="space-y-4">
            <article v-for="job in filteredJobs" :key="job.id" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div class="min-w-0 flex-1">
                        <h3 class="text-base font-semibold text-slate-900">{{ job.title }}</h3>
                        <p class="mt-1 text-sm text-slate-700">{{ job.company_name }}</p>
                        <p class="mt-1 text-sm text-slate-500">
                            {{ locationLabel(job) }} · {{ remoteLabel(job) }}
                            <span v-if="job.employment_type"> · {{ job.employment_type }}</span>
                        </p>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        <button type="button" class="btn-primary text-xs" @click="openDetails(job)">Open details</button>
                        <button type="button" class="btn-secondary text-xs text-red-700" @click="removeBookmark(job)">Remove</button>
                    </div>
                </div>

                <p v-if="salaryLabel(job)" class="mt-2 text-sm text-slate-600">{{ salaryLabel(job) }}</p>

                <p class="mt-2 text-xs text-slate-500">
                    <span v-if="job.source?.name">Source: {{ job.source.name }}</span>
                    <span v-else-if="job.source_url">Source: external listing</span>
                    <span v-else>Source not provided</span>
                    · Posted {{ postedLabel(job) }}
                    <span v-if="job.lifecycle_label"> · {{ job.lifecycle_label }}</span>
                </p>
            </article>
        </div>
    </div>
</template>

<style scoped>
.btn-primary { border-radius: 0.5rem; background: #10b981; padding: 0.4rem 0.75rem; font-size: 0.75rem; font-weight: 600; color: #0f172a; }
.btn-primary:hover { background: #34d399; }
.btn-secondary { border-radius: 0.5rem; border: 1px solid #cbd5e1; padding: 0.4rem 0.75rem; font-size: 0.75rem; font-weight: 500; color: #334155; }
.btn-secondary:hover { background: #f8fafc; }
</style>
