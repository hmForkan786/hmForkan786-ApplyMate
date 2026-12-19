<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import api from '@/services/api';

type CapabilityStatus = 'implemented' | 'partial' | 'not-implemented';

interface AdminCard {
    title: string;
    description: string;
    status: CapabilityStatus;
    to?: string;
    note: string;
}

interface HealthCheck {
    key: string;
    label: string;
    state: string;
    message: string;
}

interface SystemHealth {
    overall: 'healthy' | 'degraded' | 'unknown';
    checked_at: string;
    launcher_status_available: boolean;
    launcher_updated_at: string | null;
    checks: HealthCheck[];
}

const backendStatus = ref<'checking' | 'healthy' | 'unavailable'>('checking');
const usageSummary = ref<{ total_requests: number; successful: number; failed: number } | null>(null);
const usageNote = ref('');
const health = ref<SystemHealth | null>(null);
const healthLoading = ref(false);
const healthError = ref('');

const healthTone: Record<string, string> = {
    healthy: 'bg-emerald-100 text-emerald-800',
    degraded: 'bg-rose-100 text-rose-800',
    unknown: 'bg-slate-100 text-slate-700',
};

const checkDot: Record<string, string> = {
    RUNNING: 'bg-emerald-500',
    STARTING: 'bg-amber-400',
    WAITING: 'bg-slate-300',
    FAILED: 'bg-rose-500',
    RECOVERY_REQUIRED: 'bg-rose-500',
};

function stateLabel(state: string): string {
    return state.toLowerCase().replace(/_/g, ' ');
}

async function loadHealth(): Promise<void> {
    healthLoading.value = true;
    healthError.value = '';
    try {
        const { data } = await api.get<SystemHealth>('/admin/system-health');
        health.value = data;
    } catch {
        healthError.value = 'Could not load system health.';
    } finally {
        healthLoading.value = false;
    }
}

const cards: AdminCard[] = [
    {
        title: 'AI provider configuration',
        description: 'Provider, model, encrypted credential, fallback provider and connection status.',
        status: 'implemented',
        to: '/ai-settings',
        note: 'Admin-only API endpoints; credential values are never displayed after saving.',
    },
    {
        title: 'Job source management',
        description: 'Configure and review job source integrations.',
        status: 'implemented',
        to: '/job-sources',
        note: 'Uses the existing authenticated job-source endpoints.',
    },
    {
        title: 'Backup and restore',
        description: 'Create verified backups and restore with explicit confirmation.',
        status: 'implemented',
        to: '/backup',
        note: 'Uses the existing admin-protected backup endpoints.',
    },
    {
        title: 'Update management',
        description: 'Verify, stage, install and roll back approved updates.',
        status: 'implemented',
        to: '/updates',
        note: 'Uses the existing admin-protected update endpoints.',
    },
    {
        title: 'Role & permission management',
        description: 'Inspect role grants and manage explicit backend-enforced permissions.',
        status: 'implemented',
        to: '/admin/roles',
        note: 'Requires roles.view; Super Admin authority is protected and read-only to others.',
    },
    {
        title: 'User management',
        description: 'Create, edit, search and manage user accounts, roles and status.',
        status: 'implemented',
        to: '/admin/users',
        note: 'Permission-protected endpoints; Super Admin only for role assignment.',
    },
    {
        title: 'System settings',
        description: 'Application-wide switches: new-account registration and the recommended-jobs threshold.',
        status: 'implemented',
        to: '/admin/system-settings',
        note: 'Super Admin can change; admins can view. Every change is audited.',
    },
    {
        title: 'Audit logs',
        description: 'Who changed what and when: users, roles, settings, backups, updates and registrations.',
        status: 'implemented',
        to: '/admin/audit-logs',
        note: 'Read-only and admin-only; filterable by event.',
    },
];

const statusClass: Record<CapabilityStatus, string> = {
    implemented: 'bg-emerald-100 text-emerald-800',
    partial: 'bg-amber-100 text-amber-800',
    'not-implemented': 'bg-slate-100 text-slate-600',
};

async function load(): Promise<void> {
    try {
        const { data } = await api.get('/health');
        backendStatus.value = data.status === 'healthy' ? 'healthy' : 'unavailable';
    } catch {
        backendStatus.value = 'unavailable';
    }

    try {
        const { data } = await api.get('/ai/usage');
        usageSummary.value = data.summary ?? null;
    } catch {
        usageNote.value = 'AI usage summary requires admin access.';
    }

    await loadHealth();
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Admin Dashboard"
            description="System overview and administration. Available to authorized administrators only."
        />

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <h2 class="text-base font-semibold text-slate-900">System overview</h2>
            <div class="mt-3 grid gap-4 sm:grid-cols-3">
                <div class="rounded-lg bg-slate-50 p-4">
                    <p class="text-xs font-medium uppercase tracking-wide text-slate-500">Backend</p>
                    <p class="mt-1 text-sm font-semibold text-slate-900">{{ backendStatus }}</p>
                </div>
                <div class="rounded-lg bg-slate-50 p-4">
                    <p class="text-xs font-medium uppercase tracking-wide text-slate-500">AI requests</p>
                    <p class="mt-1 text-sm font-semibold text-slate-900">
                        {{ usageSummary ? usageSummary.total_requests : 'Unavailable' }}
                    </p>
                    <p v-if="usageNote" class="mt-1 text-xs text-slate-500">{{ usageNote }}</p>
                </div>
                <div class="rounded-lg bg-slate-50 p-4">
                    <p class="text-xs font-medium uppercase tracking-wide text-slate-500">Role</p>
                    <p class="mt-1 text-sm font-semibold text-slate-900">Administrator</p>
                </div>
            </div>
        </section>

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <div class="flex flex-wrap items-center justify-between gap-3">
                <div>
                    <h2 class="text-base font-semibold text-slate-900">System health and diagnostics</h2>
                    <p class="mt-1 text-xs text-slate-500">
                        Live state of the desktop runtime and its services. Read-only; no secrets are shown.
                    </p>
                </div>
                <div class="flex items-center gap-2">
                    <span
                        v-if="health"
                        class="rounded-full px-3 py-1 text-xs font-semibold"
                        :class="healthTone[health.overall]"
                    >{{ health.overall }}</span>
                    <button
                        type="button"
                        class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 disabled:opacity-50"
                        :disabled="healthLoading"
                        @click="loadHealth"
                    >{{ healthLoading ? 'Checking…' : 'Check again' }}</button>
                </div>
            </div>

            <p v-if="healthError" class="mt-3 text-sm text-rose-700">{{ healthError }}</p>

            <ul v-if="health" class="mt-4 divide-y divide-slate-100">
                <li v-for="check in health.checks" :key="check.key" class="flex items-start justify-between gap-4 py-2.5">
                    <div class="flex min-w-0 items-start gap-3">
                        <span class="mt-1.5 h-2.5 w-2.5 shrink-0 rounded-full" :class="checkDot[check.state] ?? 'bg-slate-300'"></span>
                        <div class="min-w-0">
                            <p class="text-sm font-medium text-slate-800">{{ check.label }}</p>
                            <p class="truncate text-xs text-slate-500">{{ check.message }}</p>
                        </div>
                    </div>
                    <span class="shrink-0 text-xs font-medium capitalize text-slate-600">{{ stateLabel(check.state) }}</span>
                </li>
            </ul>

            <p v-if="health" class="mt-3 text-xs text-slate-400">
                Checked {{ new Date(health.checked_at).toLocaleTimeString() }}
                <span v-if="health.launcher_updated_at"> · launcher status updated {{ new Date(health.launcher_updated_at).toLocaleTimeString() }}</span>
                <span v-else-if="!health.launcher_status_available"> · launcher status file not found</span>
            </p>
        </section>

        <section class="mt-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <article v-for="card in cards" :key="card.title" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-start justify-between gap-3">
                    <h2 class="text-sm font-semibold text-slate-900">{{ card.title }}</h2>
                    <span class="rounded-full px-2 py-0.5 text-xs font-medium" :class="statusClass[card.status]">
                        {{ card.status.replace('-', ' ') }}
                    </span>
                </div>
                <p class="mt-2 text-sm text-slate-600">{{ card.description }}</p>
                <p class="mt-3 text-xs text-slate-500">{{ card.note }}</p>
                <router-link
                    v-if="card.to"
                    :to="card.to"
                    class="mt-4 inline-flex text-sm font-medium text-emerald-600 hover:text-emerald-500"
                >
                    Open →
                </router-link>
            </article>
        </section>
    </div>
</template>
