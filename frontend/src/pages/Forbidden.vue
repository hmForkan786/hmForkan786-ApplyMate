<script setup lang="ts">
import { useRoute } from 'vue-router';

const route = useRoute();
</script>

<template>
    <div class="mx-auto max-w-xl py-16 text-center">
        <p class="text-sm font-semibold uppercase tracking-wide text-rose-600">403</p>
        <h1 class="mt-2 text-2xl font-semibold text-slate-900">Access denied</h1>
        <p class="mt-3 text-sm text-slate-500">
            Your account does not have permission to open
            <code class="rounded bg-slate-100 px-1.5 py-0.5 text-xs">{{ route.fullPath }}</code>.
        </p>
        <router-link
            :to="{ name: 'dashboard' }"
            class="mt-6 inline-flex rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 hover:bg-emerald-400"
        >
            Back to Dashboard
        </router-link>
    </div>
</template>
