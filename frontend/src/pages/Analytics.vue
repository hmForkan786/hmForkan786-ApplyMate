<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { getApplicationAnalytics } from '@/services/job';
import type { ApplicationAnalytics } from '@/types/job';

const loading = ref(true);
const error = ref('');
const data = ref<ApplicationAnalytics | null>(null);
const from = ref('');
const to = ref('');

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        data.value = await getApplicationAnalytics({
            from: from.value || undefined,
            to: to.value || undefined,
        });
    } catch {
        error.value = 'Failed to load analytics.';
    } finally {
        loading.value = false;
    }
}

function applyRange(): void {
    void load();
}

function clearRange(): void {
    from.value = '';
    to.value = '';
    void load();
}

const maxOverTime = (d: ApplicationAnalytics | null): number => {
    if (!d) return 1;
    const vals = Object.values(d.applications_over_time ?? {});
    return Math.max(1, ...vals);
};

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Application Analytics" description="Performance insights from your existing application records." />

        <!-- Date range filter -->
        <section class="mb-6 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
            <div class="flex flex-wrap items-end gap-3">
                <div>
                    <label class="mb-1 block text-xs text-slate-600">From</label>
                    <input v-model="from" type="date" class="input" />
                </div>
                <div>
                    <label class="mb-1 block text-xs text-slate-600">To</label>
                    <input v-model="to" type="date" class="input" />
                </div>
                <button type="button" class="btn-primary" @click="applyRange">Apply</button>
                <button type="button" class="btn-secondary" @click="clearRange">Clear</button>
            </div>
        </section>

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading analytics…</p>
        </div>

        <template v-else-if="data">
            <!-- Empty state -->
            <div v-if="data.insufficient_data" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
                <p class="text-sm font-medium text-slate-900">No application history yet</p>
                <p class="mt-1 text-sm text-slate-500">Track applications from Discover Jobs to see analytics here.</p>
            </div>

            <template v-else>
                <!-- Stat cards -->
                <section aria-label="Analytics overview" class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Total applications</p>
                        <p class="mt-1 text-2xl font-semibold text-slate-900">{{ data.total_applications }}</p>
                    </div>
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Interview rate</p>
                        <p class="mt-1 text-2xl font-semibold text-slate-900">{{ data.interview_rate ?? 'N/A' }}<span v-if="data.interview_rate !== null">%</span></p>
                        <p class="mt-1 text-xs text-slate-500">{{ data.interview_count }} interviews</p>
                    </div>
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Offer rate</p>
                        <p class="mt-1 text-2xl font-semibold text-slate-900">{{ data.offer_rate ?? 'N/A' }}<span v-if="data.offer_rate !== null">%</span></p>
                        <p class="mt-1 text-xs text-slate-500">{{ data.offer_count }} offers</p>
                    </div>
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Rejection rate</p>
                        <p class="mt-1 text-2xl font-semibold text-slate-900">{{ data.rejection_rate ?? 'N/A' }}<span v-if="data.rejection_rate !== null">%</span></p>
                        <p class="mt-1 text-xs text-slate-500">{{ data.rejected_count }} rejections</p>
                    </div>
                </section>

                <!-- Additional rates -->
                <section class="mt-6 grid grid-cols-1 gap-4 sm:grid-cols-3">
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Response rate</p>
                        <p class="mt-1 text-xl font-semibold text-slate-900">{{ data.response_rate ?? 'N/A' }}<span v-if="data.response_rate !== null">%</span></p>
                    </div>
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Preparation rate</p>
                        <p class="mt-1 text-xl font-semibold text-slate-900">{{ data.preparation_rate ?? 'N/A' }}<span v-if="data.preparation_rate !== null">%</span></p>
                        <p class="mt-1 text-xs text-slate-500">{{ data.prepared_count }} prepared</p>
                    </div>
                    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                        <p class="text-xs font-medium text-slate-500">Readiness rate</p>
                        <p class="mt-1 text-xl font-semibold text-slate-900">{{ data.readiness_rate ?? 'N/A' }}<span v-if="data.readiness_rate !== null">%</span></p>
                        <p class="mt-1 text-xs text-slate-500">{{ data.ready_count }} ready</p>
                    </div>
                </section>

                <!-- Status distribution -->
                <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 class="text-sm font-medium text-slate-500">Applications by status</h2>
                    <div class="mt-3 flex flex-wrap gap-2">
                        <span v-for="(count, status) in (data.by_status ?? {})" :key="status" class="rounded-full bg-slate-100 px-3 py-1 text-xs font-medium text-slate-700 ring-1 ring-inset ring-slate-200">
                            {{ status }}: {{ count }}
                        </span>
                    </div>
                </section>

                <!-- Activity over time (CSS bars) -->
                <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 class="text-sm font-medium text-slate-500">Applications over time</h2>
                    <div v-if="Object.keys(data.applications_over_time ?? {}).length === 0" class="mt-3 text-sm text-slate-400">No activity in range.</div>
                    <div v-else class="mt-3 space-y-1.5">
                        <div v-for="(count, date) in (data.applications_over_time ?? {})" :key="date" class="flex items-center gap-2 text-xs">
                            <span class="w-24 shrink-0 text-slate-600">{{ date }}</span>
                            <div class="h-4 flex-1 overflow-hidden rounded bg-slate-100">
                                <div class="h-full bg-emerald-500" :style="{ width: ((count / maxOverTime(data)) * 100) + '%' }"></div>
                            </div>
                            <span class="w-8 text-right text-slate-700">{{ count }}</span>
                        </div>
                    </div>
                </section>

                <!-- Definitions -->
                <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 class="text-sm font-medium text-slate-500">Metric definitions</h2>
                    <ul class="mt-3 space-y-1 text-xs text-slate-600">
                        <li v-for="(def, key) in (data.definitions ?? {})" :key="key">
                            <span class="font-medium text-slate-700">{{ key.replace(/_/g, ' ') }}:</span> {{ def }}
                        </li>
                    </ul>
                    <p class="mt-3 text-[11px] text-slate-500">Statistics are calculated from existing records only. Rates are null when there is insufficient data. No success guarantees are made.</p>
                </section>
            </template>
        </template>
    </div>
</template>

<style scoped>
.input { border: 1px solid #cbd5e1; border-radius: 0.5rem; padding: 0.5rem 0.75rem; font-size: 0.875rem; color: #0f172a; }
.btn-primary { border-radius: 0.5rem; background: #10b981; padding: 0.5rem 0.75rem; font-size: 0.875rem; font-weight: 600; color: #0f172a; }
.btn-primary:hover { background: #34d399; }
.btn-secondary { border-radius: 0.5rem; border: 1px solid #cbd5e1; padding: 0.5rem 0.75rem; font-size: 0.875rem; font-weight: 500; color: #334155; }
.btn-secondary:hover { background: #f8fafc; }
</style>