<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { adminService, type AuditEntry } from '@/services/admin';

const rows = ref<AuditEntry[]>([]);
const events = ref<string[]>([]);
const page = ref(1);
const lastPage = ref(1);
const total = ref(0);
const eventFilter = ref('');
const loading = ref(false);
const error = ref('');

const hasRows = computed(() => rows.value.length > 0);

function humanize(event: string): string {
    const text = event.replace(/[._]/g, ' ');
    return text.charAt(0).toUpperCase() + text.slice(1);
}

function summarize(context: Record<string, unknown> | null): string {
    if (!context) return '';
    return Object.entries(context)
        .map(([key, value]) => `${key}: ${typeof value === 'object' ? JSON.stringify(value) : String(value)}`)
        .join(' · ');
}

function formatTime(iso: string | null): string {
    return iso ? new Date(iso).toLocaleString() : '—';
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const { data } = await adminService.auditLogs({
            page: page.value,
            event: eventFilter.value || undefined,
        });
        rows.value = data.data.data;
        lastPage.value = data.data.last_page;
        total.value = data.data.total;
        events.value = data.events;
    } catch {
        error.value = 'Could not load the audit log.';
    } finally {
        loading.value = false;
    }
}

watch(eventFilter, () => {
    page.value = 1;
    void load();
});

function go(delta: number): void {
    const next = page.value + delta;
    if (next < 1 || next > lastPage.value) return;
    page.value = next;
    void load();
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Audit Logs"
            description="A read-only record of administrative actions: users, roles, settings, backups, updates and registrations."
        />

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <div class="flex flex-wrap items-end justify-between gap-3">
                <p class="text-xs text-slate-500">{{ total }} recorded event{{ total === 1 ? '' : 's' }}</p>
                <label class="text-xs font-medium text-slate-600">
                    Filter by event
                    <select
                        v-model="eventFilter"
                        class="mt-1 block w-56 rounded-lg border border-slate-300 px-3 py-2 text-sm"
                    >
                        <option value="">All events</option>
                        <option v-for="name in events" :key="name" :value="name">{{ humanize(name) }}</option>
                    </select>
                </label>
            </div>

            <p v-if="error" class="mt-4 text-sm text-rose-700">{{ error }}</p>
            <p v-else-if="loading" class="mt-4 text-sm text-slate-500">Loading…</p>
            <p v-else-if="!hasRows" class="mt-6 text-center text-sm text-slate-400">No administrative events recorded yet.</p>

            <div v-else class="mt-4 overflow-x-auto">
                <table class="min-w-full divide-y divide-slate-200 text-sm">
                    <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                        <tr>
                            <th class="px-3 py-2">When</th>
                            <th class="px-3 py-2">Event</th>
                            <th class="px-3 py-2">By</th>
                            <th class="px-3 py-2">Details</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-slate-100">
                        <tr v-for="row in rows" :key="row.id" class="align-top">
                            <td class="whitespace-nowrap px-3 py-2 text-xs text-slate-500">{{ formatTime(row.created_at) }}</td>
                            <td class="px-3 py-2">
                                <span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-700">
                                    {{ humanize(row.event) }}
                                </span>
                            </td>
                            <td class="px-3 py-2 text-xs text-slate-700">{{ row.actor_email ?? 'System' }}</td>
                            <td class="px-3 py-2 text-xs text-slate-500">
                                <span v-if="row.subject_type">{{ row.subject_type }} #{{ row.subject_id }}</span>
                                <span v-if="row.subject_type && row.context"> · </span>
                                <span>{{ summarize(row.context) }}</span>
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>

            <div v-if="lastPage > 1" class="mt-4 flex items-center justify-between text-sm">
                <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 disabled:opacity-40"
                    :disabled="page <= 1 || loading"
                    @click="go(-1)"
                >← Newer</button>
                <span class="text-xs text-slate-500">Page {{ page }} of {{ lastPage }}</span>
                <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-3 py-1.5 text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 disabled:opacity-40"
                    :disabled="page >= lastPage || loading"
                    @click="go(1)"
                >Older →</button>
            </div>
        </section>
    </div>
</template>
