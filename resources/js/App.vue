<script setup lang="ts">
import { computed } from 'vue';
import { useRoute } from 'vue-router';
import AppLayout from '@/layouts/AppLayout.vue';

/**
 * Auth pages (login/register) render standalone via AuthLayout inside
 * their own route component; all app pages share the sidebar layout.
 */
const route = useRoute();
const isAuthPage = computed(() => route.meta.layout === 'auth');
</script>

<template>
    <AppLayout v-if="!isAuthPage" />
    <router-view v-else />
</template>
