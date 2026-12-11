<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useRoute } from 'vue-router';
import AppLayout from '@/layouts/AppLayout.vue';
import AppErrorBoundary from '@/components/common/AppErrorBoundary.vue';
import { logger } from '@/services/logger';

/**
 * Auth pages (login/register) render standalone via AuthLayout inside
 * their own route component; all app pages share the sidebar layout.
 * The whole tree sits inside an error boundary so one broken page
 * cannot white-screen the app; the offline banner stays outside it so
 * connectivity problems are always visible.
 */
const route = useRoute();
const isAuthPage = computed(() => route.meta.layout === 'auth');

const isOnline = ref(navigator.onLine);

function handleOnline(): void {
    isOnline.value = true;
    logger.info('Network connection restored');
}

function handleOffline(): void {
    isOnline.value = false;
    logger.warn('Network connection lost');
}

onMounted(() => {
    window.addEventListener('online', handleOnline);
    window.addEventListener('offline', handleOffline);
});

onBeforeUnmount(() => {
    window.removeEventListener('online', handleOnline);
    window.removeEventListener('offline', handleOffline);
});
</script>

<template>
    <div
        v-if="!isOnline"
        role="alert"
        class="fixed inset-x-0 top-0 z-50 bg-rose-600 px-4 py-2 text-center text-sm font-medium text-white"
    >
        You are offline. Changes may not save until the connection returns.
    </div>
    <AppErrorBoundary>
        <AppLayout v-if="!isAuthPage" />
        <router-view v-else />
    </AppErrorBoundary>
</template>
