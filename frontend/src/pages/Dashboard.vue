<script setup lang="ts">
import StatCard from '@/components/common/StatCard.vue';
import HealthStatus from '@/components/common/HealthStatus.vue';
import { useAuthStore } from '@/stores/auth';
import api from '@/services/api';
import { onMounted, ref } from 'vue';

const auth = useAuthStore();

const loading = ref(true);
const error = ref('');
const data = ref<any>(null);

const displayName = (): string => {
    const name = auth.user?.name?.trim();
    if (name) return name.split(/\s+/)[0];
    return auth.user?.email.split('@')[0] ?? 'there';
};

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const res = await api.get('/dashboard');
        data.value = res.data;
    } catch {
        error.value = 'Failed to load dashboard.';
    } finally {
        loading.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <!-- Welcome section -->
        <header class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight text-slate-900">
                Welcome back, {{ displayName() }}
            </h1>
            <p class="mt-1 text-sm text-slate-500">Here's your job search at a glance</p>
        </header>

        <!-- Stat cards -->
        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading dashboard…</p>
        </div>
        <p v-else-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>

        <template v-else>
            <section aria-label="Application overview" class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
                <StatCard title="Total applications" :value="String(data?.total_applications ?? 0)" hint="All tracked" />
                <StatCard title="Recommended jobs" :value="String(data?.recommended_count ?? 0)" hint="Score ≥ 60" />
                <StatCard title="Profile completion" :value="(data?.profile_completion ?? 0) + '%'" hint="Profile readiness" />
                <StatCard title="Overdue follow-ups" :value="String((data?.overdue_followups ?? []).length)" hint="Needs attention" />
            </section>

            <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-sm font-medium text-slate-500">Applications by status</h2>
                <div class="mt-3 flex flex-wrap gap-2">
                    <span
                        v-for="(count, status) in (data?.by_status ?? {})"
                        :key="status"
                        class="rounded-full bg-slate-100 px-3 py-1 text-xs font-medium text-slate-700 ring-1 ring-inset ring-slate-200"
                    >
                        {{ status }}: {{ count }}
                    </span>
                </div>
            </section>

            <section class="mt-6 grid grid-cols-1 gap-6 xl:grid-cols-2">
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 class="text-sm font-medium text-slate-500">Upcoming interviews</h2>
                    <ul class="mt-3 space-y-2">
                        <li v-for="a in (data?.upcoming_interviews ?? [])" :key="a.id" class="text-sm text-slate-700">
                            {{ a.job_listing?.title ?? 'Application' }} — {{ new Date(a.interview_date).toLocaleString() }}
                        </li>
                        <li v-if="!(data?.upcoming_interviews?.length)" class="text-sm text-slate-400">None scheduled.</li>
                    </ul>
                </div>
                <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 class="text-sm font-medium text-slate-500">Overdue follow-ups</h2>
                    <ul class="mt-3 space-y-2">
                        <li v-for="a in (data?.overdue_followups ?? [])" :key="a.id" class="text-sm text-red-700">
                            {{ a.job_listing?.title ?? 'Application' }} — {{ a.follow_up_date }}
                        </li>
                        <li v-if="!(data?.overdue_followups?.length)" class="text-sm text-slate-400">None overdue.</li>
                    </ul>
                </div>
            </section>

            <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-sm font-medium text-slate-500">Recent activity</h2>
                <ul class="mt-3 divide-y divide-slate-100">
                    <li v-for="a in (data?.recent_activity ?? [])" :key="a.id" class="py-2 text-sm text-slate-700">
                        {{ a.job_listing?.title ?? 'Application' }} — {{ a.status }}
                    </li>
                    <li v-if="!(data?.recent_activity?.length)" class="py-2 text-sm text-slate-400">No activity yet.</li>
                </ul>
            </section>

            <section class="mt-6">
                <HealthStatus />
            </section>
        </template>
    </div>
</template>
