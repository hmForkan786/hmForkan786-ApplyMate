<script setup lang="ts">
import { useRoute, useRouter } from 'vue-router';
import { useAuthStore } from '@/stores/auth';
import api from '@/services/api';
import { ref, onMounted } from 'vue';

defineEmits<{ navigate: [] }>();

const auth = useAuthStore();
const router = useRouter();
const route = useRoute();

const unread = ref(0);
const notifications = ref<any[]>([]);
const showDropdown = ref(false);

async function loadUnread(): Promise<void> {
    try {
        const { data } = await api.get('/notifications/unread-count');
        unread.value = data.unread ?? 0;
    } catch {
        // ignore
    }
}

async function loadNotifications(): Promise<void> {
    try {
        const { data } = await api.get('/notifications');
        notifications.value = data.data ?? [];
    } catch {
        // ignore
    }
}

async function toggleDropdown(): Promise<void> {
    showDropdown.value = !showDropdown.value;
    if (showDropdown.value) await loadNotifications();
}

async function markRead(n: any): Promise<void> {
    try {
        await api.patch(`/notifications/${n.id}/read`);
        n.read_at = new Date().toISOString();
        unread.value = Math.max(0, unread.value - 1);
    } catch {
        // ignore
    }
}

async function markAllRead(): Promise<void> {
    try {
        await api.post('/notifications/read-all');
        notifications.value.forEach((n) => (n.read_at = new Date().toISOString()));
        unread.value = 0;
    } catch {
        // ignore
    }
}

onMounted(loadUnread);

const initial = (): string => auth.user?.name?.trim().charAt(0).toUpperCase() ?? '?';

const displayName = (): string => {
    const name = auth.user?.name?.trim();
    if (name) return name.split(/\s+/)[0];
    return auth.user?.email.split('@')[0] ?? 'Account';
};

interface NavLink {
    to: string;
    label: string;
    icon: string;
}

const links: NavLink[] = [
    { to: '/', label: 'Dashboard', icon: 'home' },
    { to: '/jobs', label: 'Discover Jobs', icon: 'search' },
    { to: '/saved-searches', label: 'Saved Searches', icon: 'search' },
    { to: '/analytics', label: 'Analytics', icon: 'search' },
    { to: '/recommended', label: 'Recommended', icon: 'search' },
    { to: '/applications', label: 'Applications', icon: 'briefcase' },
    { to: '/profile', label: 'My Profile', icon: 'user' },
    { to: '/settings', label: 'Settings', icon: 'cog' },
    { to: '/preferences', label: 'Job Preferences', icon: 'search' },
    { to: '/ai-settings', label: 'AI Settings', icon: 'cog' },
    { to: '/job-sources', label: 'Job Sources', icon: 'cog' },
    { to: '/browser-automation', label: 'Browser Auto', icon: 'search' },
];

const icons: Record<string, string[]> = {
    home: ['M3 11.5 12 3.75l9 7.75', 'M5.5 10.5V20.25h13V10.5'],
    search: ['m21 21-5.197-5.197m0 0A7.5 7.5 0 1 0 5.196 5.196a7.5 7.5 0 0 0 10.607 10.607Z'],
    briefcase: ['M3.75 9.75h16.5v10.5H3.75z', 'M8.25 9.75v-3a1.5 1.5 0 0 1 1.5-1.5h4.5a1.5 1.5 0 0 1 1.5 1.5v3', 'M3.75 14.25h16.5'],
    user: ['M12 14a5 5 0 1 0 0-10 5 5 0 0 0 0 10Z', 'M3.5 21a8.5 8.5 0 0 1 17 0'],
    cog: ['M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z', 'M12 2.25v2.5m0 14.5v2.5m9.75-9.75h-2.5m-14.5 0h-2.5m16.54-6.54-1.77 1.77M6.98 17.02l-1.77 1.77m13.58 0-1.77-1.77M6.98 6.98 5.21 5.21'],
};


const isActive = (link: NavLink): boolean => route.path === link.to;

async function signOut(): Promise<void> {
    try {
        await (await import('@/services/auth')).logout();
    } finally {
        await router.push({ name: 'login' });
    }
}
</script>

<template>
    <div class="flex h-full flex-col">
        <div class="flex items-center justify-between px-6 py-5">
            <div class="flex items-center gap-3">
                <span class="flex h-9 w-9 items-center justify-center rounded-lg bg-emerald-500 text-sm font-bold text-slate-900" aria-hidden="true">AM</span>
                <div>
                    <p class="text-sm font-semibold text-white">ApplyMate</p>
                    <p class="text-xs text-slate-400">Your Personal AI Job Assistant</p>
                </div>
            </div>
            <button type="button" class="rounded-md p-1.5 text-slate-400 hover:text-white lg:hidden" aria-label="Close navigation menu" @click="$emit('navigate')">
                <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18 18 6M6 6l12 12" /></svg>
            </button>
        </div>

        <nav class="mt-4 flex-1 space-y-1 px-3" aria-label="Main navigation">
            <router-link
                v-for="link in links"
                :key="link.to"
                :to="link.to"
                class="flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-800 hover:text-white"
                :class="{ 'bg-slate-800 text-white': isActive(link) }"
                @click="$emit('navigate')"
            >
                <svg class="h-5 w-5 shrink-0" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" aria-hidden="true">
                    <path v-for="(d, index) in icons[link.icon]" :key="index" stroke-linecap="round" stroke-linejoin="round" :d="d" />
                </svg>
                {{ link.label }}
            </router-link>
        </nav>

        <!-- Notifications -->
        <div class="border-t border-slate-800 px-6 py-3">
            <button type="button" class="relative flex w-full items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium text-slate-300 transition-colors hover:bg-slate-800 hover:text-white" @click="toggleDropdown">
                <svg class="h-5 w-5 shrink-0" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" aria-hidden="true">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M14.857 17.082a23.848 23.848 0 0 0 5.454-1.31A8.967 8.967 0 0 1 18 9.75V9A6 6 0 0 0 6 9v.75a8.967 8.967 0 0 1-2.312 6.022c1.733.64 3.56 1.085 5.455 1.31m5.714 0a24.255 24.255 0 0 1-5.714 0m5.714 0a3 3 0 1 1-5.714 0" />
                </svg>
                Notifications
                <span v-if="unread > 0" class="ml-auto rounded-full bg-red-500 px-2 py-0.5 text-xs font-semibold text-white">{{ unread }}</span>
            </button>
            <div v-if="showDropdown" class="mt-2 max-h-64 overflow-y-auto rounded-lg bg-slate-800 p-2">
                <button type="button" class="mb-2 w-full text-right text-xs text-slate-400 hover:text-white" @click="markAllRead">Mark all read</button>
                <div v-for="n in notifications" :key="n.id" class="mb-2 rounded bg-slate-700 p-2 text-xs text-slate-200">
                    <p class="font-medium text-white">{{ n.title }}</p>
                    <p class="mt-0.5 text-slate-300">{{ n.message }}</p>
                    <button type="button" class="mt-1 text-emerald-400 hover:text-emerald-300" @click="markRead(n)">Mark read</button>
                </div>
                <p v-if="notifications.length === 0" class="text-xs text-slate-400">No notifications.</p>
            </div>
        </div>
        <div class="border-t border-slate-800 px-6 py-4">
            <div class="flex items-center justify-between gap-3">
                <div class="flex min-w-0 items-center gap-3">
                    <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-slate-700 text-xs font-semibold text-white" aria-hidden="true">
                        {{ initial() }}
                    </span>
                    <div class="min-w-0">
                        <p class="truncate text-sm font-medium text-white">{{ displayName() }}</p>
                        <p class="truncate text-xs text-slate-400">{{ auth.user?.email }}</p>
                    </div>
                </div>
                <button type="button" class="shrink-0 rounded-md p-1.5 text-slate-400 hover:bg-slate-800 hover:text-white" aria-label="Log out" @click="signOut">
                    <svg class="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" aria-hidden="true">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M15.75 9V5.25A2.25 2.25 0 0 0 13.5 3h-6a2.25 2.25 0 0 0-2.25 2.25v13.5A2.25 2.25 0 0 0 7.5 21h6a2.25 2.25 0 0 0 2.25-2.25V15m3 0 3-3m0 0-3-3m3 3H9" />
                    </svg>
                </button>
            </div>
            <p class="mt-3 text-xs text-slate-500">ApplyMate &middot; v1.0.0</p>
        </div>
    </div>
</template>
