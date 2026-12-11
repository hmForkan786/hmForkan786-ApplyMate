<script setup lang="ts">
defineProps<{
    title: string;
    value: string;
    hint?: string;
}>();
</script>

<template>
    <div class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
        <h2 class="text-sm font-medium text-slate-500">{{ title }}</h2>
        <p class="mt-2 text-3xl font-semibold tracking-tight text-slate-900">
            {{ value }}
        </p>
        <p v-if="hint" class="mt-2 inline-flex items-center rounded-full bg-amber-50 px-2 py-0.5 text-xs font-medium text-amber-700 ring-1 ring-inset ring-amber-200">
            {{ hint }}
        </p>
    </div>
</template>
