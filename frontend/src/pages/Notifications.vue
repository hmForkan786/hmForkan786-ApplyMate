<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    getUnreadNotificationCount,
    listNotifications,
    markAllNotificationsRead,
    markNotificationRead,
    type NotificationItem,
} from '@/services/notification';

/**
 * Dedicated in-app notification inbox.
 *
 * This page only consumes the existing owner-scoped list/read APIs. It does
 * not create notifications, send e-mail, push messages or submit applications.
 * Pagination is respected: only the requested page is downloaded.
 */
const router = useRouter();
const loading = ref(true);
const loadingMore = ref(false);
const workingId = ref<number | null>(null);
const markAllWorking = ref(false);
const error = ref('');
const actionError = ref('');
const notifications = ref<NotificationItem[]>([]);
const unread = ref<number | null>(null);
const currentPage = ref(1);
const lastPage = ref(1);
const total = ref(0);

const hasMore = computed(() => currentPage.value < lastPage.value);

function errorMessage(e: unknown, fallback: string): string {
    const message = (e as { response?: { data?: { message?: string } } })?.response?.data?.message;
    return message || fallback;
}

function broadcastNotificationsUpdated(): void {
    window.dispatchEvent(new Event('applymate:notifications-updated'));
}

async function refreshUnread(): Promise<void> {
    try {
        unread.value = await getUnreadNotificationCount();
    } catch {
        // Unread count is supplementary; keep the last known value.
    }
}

async function loadPage(page: number): Promise<void> {
    const result = await listNotifications(page);
    const incoming = result.data ?? [];

    if (page === 1) {
        notifications.value = incoming;
    } else {
        const knownIds = new Set(notifications.value.map((item) => item.id));
        notifications.value = [
            ...notifications.value,
            ...incoming.filter((item) => !knownIds.has(item.id)),
        ];
    }

    currentPage.value = result.current_page ?? page;
    lastPage.value = result.last_page ?? page;
    total.value = result.total ?? notifications.value.length;
}

async function loadInitial(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        await loadPage(1);
    } catch (e: unknown) {
        error.value = errorMessage(e, 'Failed to load notifications. Please try again.');
    } finally {
        loading.value = false;
    }
    await refreshUnread();
}

async function loadMore(): Promise<void> {
    if (loadingMore.value || !hasMore.value) return;
    loadingMore.value = true;
    actionError.value = '';
    try {
        await loadPage(currentPage.value + 1);
    } catch (e: unknown) {
        actionError.value = errorMessage(e, 'Failed to load more notifications.');
    } finally {
        loadingMore.value = false;
    }
}

async function markRead(item: NotificationItem): Promise<void> {
    if (item.read_at || workingId.value !== null) return;
    workingId.value = item.id;
    actionError.value = '';
    try {
        const updated = await markNotificationRead(item.id);
        const index = notifications.value.findIndex((current) => current.id === item.id);
        if (index !== -1) {
            const merged: NotificationItem = {
                ...item,
                ...updated,
                job_listing: item.job_listing ?? updated.job_listing ?? null,
                read_at: updated.read_at ?? new Date().toISOString(),
            };
            notifications.value.splice(index, 1, merged);
            notifications.value = [...notifications.value];
        }
        await refreshUnread();
        broadcastNotificationsUpdated();
    } catch (e: unknown) {
        actionError.value = errorMessage(e, 'Failed to mark this notification as read.');
    } finally {
        workingId.value = null;
    }
}

async function markAllRead(): Promise<void> {
    if (markAllWorking.value || unread.value === 0) return;
    markAllWorking.value = true;
    actionError.value = '';
    try {
        await markAllNotificationsRead();
        const readAt = new Date().toISOString();
        notifications.value = notifications.value.map((item) => ({ ...item, read_at: item.read_at ?? readAt }));
        unread.value = 0;
        broadcastNotificationsUpdated();
    } catch (e: unknown) {
        actionError.value = errorMessage(e, 'Failed to mark all notifications as read.');
    } finally {
        markAllWorking.value = false;
    }
}

function openRelatedJob(item: NotificationItem): void {
    if (!item.job_listing_id) return;
    void router.push({ name: 'job-details', params: { id: item.job_listing_id } });
}

function typeLabel(type: string): string {
    const labels: Record<string, string> = {
        job_alert: 'Job alert',
        interview_upcoming: 'Interview reminder',
        follow_up_due: 'Follow-up reminder',
        application_status: 'Application update',
    };
    return labels[type] ?? type.replaceAll('_', ' ');
}

function formatDate(value: string | null): string {
    if (!value) return '';
    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString();
}

function jobLocation(item: NotificationItem): string {
    const job = item.job_listing;
    if (!job) return '';
    return [job.location, job.country].filter(Boolean).join(', ');
}

onMounted(loadInitial);
</script>

<template>
    <div>
        <PageHeading
            title="Notifications"
            description="Review in-app job alerts and reminders for your account only. Nothing here sends e-mail or submits an application."
        />

        <p v-if="error" class="mb-4 flex flex-wrap items-center gap-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            <span>{{ error }}</span>
            <button type="button" class="rounded border border-red-300 px-2 py-0.5 text-xs font-medium hover:bg-red-100" @click="loadInitial">Retry</button>
        </p>
        <p v-if="actionError" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ actionError }}</p>

        <div class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white px-4 py-3 shadow-sm">
            <p class="text-sm text-slate-600">
                <span class="font-semibold text-slate-900">{{ total }}</span> notification{{ total === 1 ? '' : 's' }}
                <span v-if="unread !== null"> · <span class="font-semibold text-emerald-700">{{ unread }}</span> unread</span>
            </p>
            <button
                v-if="unread !== null && unread > 0"
                type="button"
                class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-60"
                :disabled="markAllWorking"
                @click="markAllRead"
            >
                {{ markAllWorking ? 'Marking…' : 'Mark all as read' }}
            </button>
        </div>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading notifications…</p>
        </div>

        <div v-else-if="notifications.length === 0" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">No notifications yet</p>
            <p class="mt-1 text-sm text-slate-500">Saved-search alerts and reminders created for your account will appear here.</p>
            <router-link to="/saved-searches" class="mt-3 inline-block rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400">
                View saved searches
            </router-link>
        </div>

        <div v-else class="space-y-3">
            <article
                v-for="item in notifications"
                :key="item.id"
                class="rounded-xl border bg-white p-5 shadow-sm"
                :class="item.read_at ? 'border-slate-200' : 'border-emerald-300 bg-emerald-50/30'"
                :aria-label="item.read_at ? 'Read notification' : 'Unread notification'"
            >
                <div class="flex flex-wrap items-start justify-between gap-3">
                    <div class="min-w-0 flex-1">
                        <div class="flex flex-wrap items-center gap-2">
                            <span
                                class="rounded-full px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide"
                                :class="item.read_at ? 'bg-slate-100 text-slate-600' : 'bg-emerald-100 text-emerald-800'"
                            >
                                {{ item.read_at ? 'Read' : 'Unread' }}
                            </span>
                            <span class="text-[11px] font-medium text-slate-500">{{ typeLabel(item.type) }}</span>
                        </div>
                        <h3 class="mt-2 text-base font-semibold text-slate-900">{{ item.title }}</h3>
                        <p class="mt-1 text-sm text-slate-700">{{ item.message }}</p>
                        <p class="mt-2 text-xs text-slate-500">Created {{ formatDate(item.created_at) }}</p>

                        <div v-if="item.job_listing_id && item.job_listing" class="mt-3 rounded-lg border border-slate-200 bg-slate-50 p-3 text-xs text-slate-600">
                            <p class="font-medium text-slate-900">{{ item.job_listing.title }}</p>
                            <p>{{ item.job_listing.company_name }}</p>
                            <p v-if="jobLocation(item) || item.job_listing.remote_type">
                                {{ jobLocation(item) || 'Location not provided' }}
                                <span v-if="item.job_listing.remote_type"> · {{ item.job_listing.remote_type.replace('_', '-') }}</span>
                            </p>
                        </div>
                    </div>

                    <div class="flex flex-wrap gap-2">
                        <button
                            v-if="item.job_listing_id"
                            type="button"
                            class="rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-emerald-700"
                            @click="openRelatedJob(item)"
                        >
                            Open job
                        </button>
                        <button
                            v-if="!item.read_at"
                            type="button"
                            class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-60"
                            :disabled="workingId !== null"
                            @click="markRead(item)"
                        >
                            {{ workingId === item.id ? 'Marking…' : 'Mark as read' }}
                        </button>
                    </div>
                </div>
            </article>

            <div v-if="hasMore" class="pt-2 text-center">
                <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-100 disabled:opacity-60"
                    :disabled="loadingMore"
                    @click="loadMore"
                >
                    {{ loadingMore ? 'Loading…' : 'Load more' }}
                </button>
            </div>
        </div>
    </div>
</template>
