<script setup lang="ts">
import StatCard from '@/components/common/StatCard.vue';
import HealthStatus from '@/components/common/HealthStatus.vue';
import { useAuthStore } from '@/stores/auth';

const auth = useAuthStore();

/** Greeting name: first name if available, otherwise the email prefix. */
const displayName = (): string => {
    const name = auth.user?.name?.trim();
    if (name) {
        return name.split(/\s+/)[0];
    }

    return auth.user?.email.split('@')[0] ?? 'there';
};

/**
 * Demo/placeholder figures only.
 *
 * ApplyMate has not discovered real jobs or submitted real
 * applications yet — every value below is clearly labeled as demo
 * data and must be replaced with real API data in later phases.
 */
const stats = [
    { title: 'Jobs Found', value: '12', hint: 'Demo data' },
    { title: 'Applications Submitted', value: '5', hint: 'Demo data' },
    { title: 'Interviews', value: '2', hint: 'Demo data' },
    { title: 'Pending Responses', value: '3', hint: 'Demo data' },
];

const activities = [
    { id: 1, label: 'Demo — Discovered 12 jobs matching your profile', time: '2 hours ago' },
    { id: 2, label: 'Demo — Application submitted to DemoCorp (Frontend Developer)', time: '1 day ago' },
    { id: 3, label: 'Demo — Application status updated: Phone screening', time: '3 days ago' },
    { id: 4, label: 'Demo — Profile completeness increased to 80%', time: '5 days ago' },
];
</script>

<template>
    <div>
        <!-- Welcome section -->
        <header class="mb-8">
            <h1 class="text-2xl font-semibold tracking-tight text-slate-900">
                Welcome back, {{ displayName() }}
            </h1>
            <p class="mt-1 text-sm text-slate-500">Here's your job search at a glance</p>
            <p class="mt-3 max-w-2xl rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-800">
                All figures and activities shown below are placeholder demo data.
                No real jobs have been discovered and no real applications have been submitted yet.
            </p>
        </header>

        <!-- Stat cards -->
        <section aria-label="Application overview" class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <StatCard
                v-for="stat in stats"
                :key="stat.title"
                :title="stat.title"
                :value="stat.value"
                :hint="stat.hint"
            />
        </section>

        <!-- Backend health + recent activity -->
        <section class="mt-8 grid grid-cols-1 gap-6 xl:grid-cols-3">
            <div class="xl:col-span-1">
                <HealthStatus />
            </div>

            <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm xl:col-span-2">
                <div class="flex items-center justify-between">
                    <h2 class="text-sm font-medium text-slate-500">Recent activity</h2>
                    <span class="inline-flex items-center rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600 ring-1 ring-inset ring-slate-200">
                        Demo data
                    </span>
                </div>
                <ul class="mt-4 divide-y divide-slate-100">
                    <li
                        v-for="activity in activities"
                        :key="activity.id"
                        class="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
                    >
                        <p class="text-sm text-slate-700">{{ activity.label }}</p>
                        <p class="shrink-0 text-xs text-slate-500">{{ activity.time }}</p>
                    </li>
                </ul>
            </div>
        </section>
    </div>
</template>
