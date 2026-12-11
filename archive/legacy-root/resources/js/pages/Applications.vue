<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    listApplications,
    updateApplicationStatus,
    deleteApplication,
} from '@/services/application';
import type { Application, ApplicationStatus } from '@/types/application';

const loading = ref(true);
const error = ref('');
const applications = ref<Application[]>([]);
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);

const statusFilter = ref('');
const q = ref('');
const expanded = ref<number | null>(null);
const updating = ref<number | null>(null);

const statuses: ApplicationStatus[] = [
    'draft', 'saved', 'ready', 'applied', 'assessment',
    'interview', 'offer', 'rejected', 'withdrawn',
];

const statusColor: Record<ApplicationStatus, string> = {
    draft: 'bg-slate-100 text-slate-600 ring-slate-200',
    saved: 'bg-slate-100 text-slate-600 ring-slate-200',
    ready: 'bg-blue-50 text-blue-700 ring-blue-200',
    applied: 'bg-indigo-50 text-indigo-700 ring-indigo-200',
    assessment: 'bg-purple-50 text-purple-700 ring-purple-200',
    interview: 'bg-amber-50 text-amber-700 ring-amber-200',
    offer: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
    rejected: 'bg-red-50 text-red-700 ring-red-200',
    withdrawn: 'bg-slate-100 text-slate-500 ring-slate-200',
};

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const result = await listApplications({
            status: statusFilter.value || undefined,
            q: q.value || undefined,
            page: page.value,
            per_page: 15,
        });
        applications.value = result.data;
        lastPage.value = result.last_page;
        total.value = result.total;
    } catch {
        error.value = 'Failed to load applications.';
    } finally {
        loading.value = false;
    }
}

function applyFilters(): void {
    page.value = 1;
    load();
}

function goTo(p: number): void {
    if (p < 1 || p > lastPage.value) return;
    page.value = p;
    load();
}

async function changeStatus(app: Application, status: ApplicationStatus): Promise<void> {
    updating.value = app.id;
    try {
        const updated = await updateApplicationStatus(app.id, status);
        const idx = applications.value.findIndex((a) => a.id === app.id);
        if (idx !== -1) applications.value[idx] = updated;
    } catch {
        error.value = 'Failed to update status.';
    } finally {
        updating.value = null;
    }
}

async function remove(id: number): Promise<void> {
    if (!confirm('Delete this application?')) return;
    try {
        await deleteApplication(id);
        applications.value = applications.value.filter((a) => a.id !== id);
        total.value = Math.max(0, total.value - 1);
    } catch {
        error.value = 'Failed to delete application.';
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Applications"
            description="Track every application, its status, and timeline."
        />

        <!-- Filters -->
        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <input
                    v-model="q"
                    type="search"
                    placeholder="Search by job or company…"
                    class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                    @keyup.enter="applyFilters"
                />
                <select v-model="statusFilter" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                    <option value="">All statuses</option>
                    <option v-for="s in statuses" :key="s" :value="s">{{ s }}</option>
                </select>
                <div class="flex gap-2">
                    <button
                        type="button"
                        class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400"
                        @click="applyFilters"
                    >
                        Search
                    </button>
                </div>
            </div>
        </section>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading applications…</p>
        </div>

        <div v-else-if="applications.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No applications yet</p>
            <p class="mt-1 text-sm text-slate-500">
                Create an application from a job in Discover Jobs.
            </p>
        </div>

        <div v-else class="space-y-4">
            <div class="text-sm text-slate-500">{{ total }} application{{ total === 1 ? '' : 's' }}</div>

            <article
                v-for="app in applications"
                :key="app.id"
                class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"
            >
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0">
                        <h3 class="text-base font-semibold text-slate-900">
                            {{ app.job_listing?.title ?? 'Application' }}
                        </h3>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ app.job_listing?.company_name }}
                            <span v-if="app.job_listing?.location" class="text-slate-400">
                                · {{ app.job_listing.location }}
                            </span>
                        </p>
                        <div class="mt-2 flex flex-wrap items-center gap-2 text-xs">
                            <span
                                class="rounded-full px-2 py-0.5 font-medium ring-1 ring-inset"
                                :class="statusColor[app.status]"
                            >
                                {{ app.status }}
                            </span>
                            <span v-if="app.applied_date" class="text-slate-500">
                                Applied {{ app.applied_date }}
                            </span>
                            <span v-if="app.interview_date" class="text-slate-500">
                                Interview {{ new Date(app.interview_date).toLocaleString() }}
                            </span>
                        </div>
                    </div>
                    <div class="flex shrink-0 items-center gap-2">
                        <select
                            :value="app.status"
                            :disabled="updating === app.id"
                            class="rounded-lg border-slate-300 text-xs shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                            @change="changeStatus(app, ($event.target as HTMLSelectElement).value as ApplicationStatus)"
                        >
                            <option v-for="s in statuses" :key="s" :value="s">{{ s }}</option>
                        </select>
                        <button
                            type="button"
                            class="text-xs text-slate-500 hover:text-slate-800"
                            @click="expanded = expanded === app.id ? null : app.id"
                        >
                            {{ expanded === app.id ? 'Hide' : 'Details' }}
                        </button>
                        <button type="button" class="text-xs text-red-500 hover:text-red-700" @click="remove(app.id)">
                            Delete
                        </button>
                    </div>
                </div>

                <div v-if="expanded === app.id" class="mt-4 border-t border-slate-100 pt-4 space-y-3">
                    <div v-if="app.cover_letter">
                        <p class="text-xs font-medium text-slate-700">Cover letter</p>
                        <p class="mt-1 whitespace-pre-line text-sm text-slate-600">{{ app.cover_letter }}</p>
                    </div>
                    <div v-if="app.notes">
                        <p class="text-xs font-medium text-slate-700">Notes</p>
                        <p class="mt-1 whitespace-pre-line text-sm text-slate-600">{{ app.notes }}</p>
                    </div>
                    <div v-if="app.resume">
                        <p class="text-xs font-medium text-slate-700">Resume</p>
                        <p class="mt-1 text-sm text-slate-600">{{ app.resume.original_name }}</p>
                    </div>
                    <div v-if="app.status_histories && app.status_histories.length">
                        <p class="text-xs font-medium text-slate-700">Timeline</p>
                        <ul class="mt-1 space-y-1">
                            <li v-for="h in app.status_histories" :key="h.id" class="text-xs text-slate-500">
                                <span class="font-medium text-slate-700">{{ h.to_status }}</span>
                                <span v-if="h.from_status"> (from {{ h.from_status }})</span>
                                — {{ new Date(h.created_at).toLocaleString() }}
                                <span v-if="h.notes"> · {{ h.notes }}</span>
                            </li>
                        </ul>
                    </div>
                </div>
            </article>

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
