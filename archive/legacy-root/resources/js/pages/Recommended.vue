<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';
import { createApplication } from '@/services/application';
import { listApplications } from '@/services/application';
import type { Job } from '@/types/job';

interface Match {
    score: number;
    matched_skills: string[];
    missing_skills: string[];
    explanation: string[];
    warnings: string[];
    sponsorship_status: string;
    eligibility: string;
}

interface RecommendedRow {
    job: Job;
    match: Match;
}

const router = useRouter();
const loading = ref(true);
const error = ref('');
const rows = ref<RecommendedRow[]>([]);
const appliedIds = ref<Set<number>>(new Set());

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const [rec, apps] = await Promise.all([
            api.get<{ data: RecommendedRow[] }>('/jobs/recommended', { params: { per_page: 20 } }),
            listApplications({ per_page: 100 }).catch(() => ({ data: [] as any[], last_page: 1, total: 0, current_page: 1 })),
        ]);
        rows.value = rec.data.data ?? [];
        appliedIds.value = new Set((apps.data ?? []).map((a: any) => a.job_listing_id));
    } catch {
        error.value = 'Failed to load recommendations.';
    } finally {
        loading.value = false;
    }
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
            description="Jobs ranked by how well they match your profile. Keep your profile and skills up to date for better results."
        />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Computing recommendations…</p>
        </div>

        <div v-else-if="rows.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No recommendations yet</p>
            <p class="mt-1 text-sm text-slate-500">
                Add skills, experience, and a resume to your profile, or add more jobs.
            </p>
        </div>

        <div v-else class="space-y-4">
            <article
                v-for="row in rows"
                :key="row.job.id"
                class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm"
            >
                <div class="flex items-start justify-between gap-4">
                    <div class="min-w-0">
                        <div class="flex items-center gap-2">
                            <h3 class="text-base font-semibold text-slate-900">{{ row.job.title }}</h3>
                            <span
                                class="rounded-full px-2 py-0.5 text-xs font-semibold text-white"
                                :class="scoreColor(row.match.score)"
                            >
                                {{ row.match.score }}% match
                            </span>
                            <span class="text-xs text-slate-500">{{ row.match.eligibility }}</span>
                        </div>
                        <p class="mt-0.5 text-sm text-slate-600">
                            {{ row.job.company_name }}
                            <span v-if="row.job.location" class="text-slate-400"> · {{ row.job.location }}</span>
                        </p>
                    </div>
                </div>

                <div v-if="row.match.matched_skills.length" class="mt-3">
                    <p class="text-xs font-medium text-slate-700">Matched skills</p>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                        <span
                            v-for="s in row.match.matched_skills"
                            :key="s"
                            class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200"
                        >
                            {{ s }}
                        </span>
                    </div>
                </div>

                <div v-if="row.match.missing_skills.length" class="mt-3">
                    <p class="text-xs font-medium text-slate-700">Missing skills</p>
                    <div class="mt-1 flex flex-wrap gap-1.5">
                        <span
                            v-for="s in row.match.missing_skills"
                            :key="s"
                            class="rounded-full bg-red-50 px-2 py-0.5 text-xs font-medium text-red-700 ring-1 ring-inset ring-red-200"
                        >
                            {{ s }}
                        </span>
                    </div>
                </div>

                <ul v-if="row.match.explanation.length" class="mt-3 list-disc space-y-0.5 pl-5 text-xs text-slate-600">
                    <li v-for="(e, i) in row.match.explanation" :key="i">{{ e }}</li>
                </ul>

                <ul v-if="row.match.warnings.length" class="mt-3 space-y-0.5 text-xs text-amber-700">
                    <li v-for="(w, i) in row.match.warnings" :key="i">⚠ {{ w }}</li>
                </ul>

                <div class="mt-4 flex flex-wrap gap-2">
                    <button
                        v-if="!appliedIds.has(row.job.id)"
                        type="button"
                        class="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 transition-colors hover:bg-emerald-400"
                        @click="track(row.job)"
                    >
                        Track application
                    </button>
                    <span v-else class="text-xs font-medium text-slate-500">Already tracked</span>
                    <a
                        v-if="row.job.source_url"
                        :href="row.job.source_url"
                        target="_blank"
                        rel="noopener noreferrer"
                        class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-50"
                    >
                        View posting
                    </a>
                </div>
            </article>
        </div>
    </div>
</template>
