<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { checkHealth } from '@/services/health';
import { APP_VERSION } from '@/config/app';

/**
 * Desktop-style status bar pinned to the bottom of the content area.
 * It polls the public health endpoint so connection loss is visible
 * immediately instead of surfacing as a failed request later.
 */
type ConnState = 'checking' | 'connected' | 'unavailable';

const POLL_MS = 30000;

const conn = ref<ConnState>('checking');
const networkOnline = ref(navigator.onLine);
const lastChecked = ref<Date | null>(null);
let timer: ReturnType<typeof setInterval> | undefined;

async function poll(): Promise<void> {
    networkOnline.value = navigator.onLine;
    if (!networkOnline.value) {
        conn.value = 'unavailable';
        return;
    }
    try {
        await checkHealth();
        conn.value = 'connected';
    } catch {
        conn.value = 'unavailable';
    } finally {
        lastChecked.value = new Date();
    }
}

function handleOnline(): void {
    networkOnline.value = true;
    void poll();
}

function handleOffline(): void {
    networkOnline.value = false;
    conn.value = 'unavailable';
}

onMounted(() => {
    void poll();
    timer = setInterval(() => void poll(), POLL_MS);
    window.addEventListener('online', handleOnline);
    window.addEventListener('offline', handleOffline);
});

onBeforeUnmount(() => {
    if (timer !== undefined) clearInterval(timer);
    window.removeEventListener('online', handleOnline);
    window.removeEventListener('offline', handleOffline);
});

const lastCheckedLabel = (): string =>
    lastChecked.value ? lastChecked.value.toLocaleTimeString() : 'never';
</script>

<template>
    <footer
        class="fixed inset-x-0 bottom-0 z-20 flex h-7 items-center gap-3 border-t border-slate-800 bg-slate-900 px-3 text-[11px] text-slate-400 lg:left-64"
        role="status"
    >
        <button
            type="button"
            class="inline-flex items-center gap-1.5 rounded px-1 py-0.5 transition-colors hover:bg-slate-800 hover:text-white focus:outline-none focus-visible:ring-2 focus-visible:ring-white"
            :title="`API: ${conn}. Last checked ${lastCheckedLabel()}. Click to re-check.`"
            @click="poll"
        >
            <span
                class="h-1.5 w-1.5 rounded-full"
                :class="{
                    'bg-emerald-500': conn === 'connected',
                    'animate-pulse bg-slate-400': conn === 'checking',
                    'bg-red-500': conn === 'unavailable',
                }"
                aria-hidden="true"
            ></span>
            <span aria-live="polite">
                <template v-if="conn === 'connected'">API connected</template>
                <template v-else-if="conn === 'checking'">Connecting&hellip;</template>
                <template v-else>{{ networkOnline ? 'API unavailable' : 'Offline' }}</template>
            </span>
        </button>

        <span class="h-3 w-px bg-slate-700" aria-hidden="true"></span>
        <span>Local workspace</span>

        <span class="ml-auto hidden sm:inline">Checked {{ lastCheckedLabel() }}</span>
        <span class="h-3 w-px bg-slate-700" aria-hidden="true"></span>
        <span>ApplyMate v{{ APP_VERSION }}</span>
    </footer>
</template>
