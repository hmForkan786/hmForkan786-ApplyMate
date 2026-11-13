<script setup lang="ts">
import PageHeading from '@/components/common/PageHeading.vue';
</script>

<template>
    <div>
        <PageHeading
            title="Applications"
            description="Track the status of every application you have submitted."
        />
        <div class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm font-medium text-slate-900">Coming in a later phase</p>
            <p class="mt-2 text-sm text-slate-500">
                Application tracking is not implemented in this phase. No applications are stored yet.
            </p>
        </div>
    </div>
</template>
