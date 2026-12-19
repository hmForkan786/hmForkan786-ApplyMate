<script setup lang="ts">
import type { SourceDiagnosis } from '@/services/jobSources';

defineProps<{ diagnosis: SourceDiagnosis }>();
defineEmits<{ dismiss: [] }>();

const labels: Record<string, string> = {
    ok: 'Usable',
    blocked: 'Blocked by the site',
    js_only: 'JavaScript-only page',
    no_listing: 'No job listing found',
    unreachable: 'Unreachable',
};

const tones: Record<string, string> = {
    ok: 'border-emerald-200 bg-emerald-50 text-emerald-800',
    blocked: 'border-red-200 bg-red-50 text-red-800',
    js_only: 'border-amber-200 bg-amber-50 text-amber-800',
    no_listing: 'border-slate-200 bg-slate-50 text-slate-700',
    unreachable: 'border-red-200 bg-red-50 text-red-800',
};
</script>

<template>
    <div class="rounded-lg border px-3 py-2 text-sm" :class="tones[diagnosis.classification] ?? tones.no_listing" role="status">
        <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
                <p class="truncate font-medium" :title="diagnosis.url">
                    {{ diagnosis.url }} &mdash; {{ labels[diagnosis.classification] ?? diagnosis.classification }}
                </p>
                <p class="mt-1">{{ diagnosis.detail }}</p>
                <p v-if="diagnosis.suggested_method" class="mt-1">
                    Suggested method: <span class="font-medium">{{ diagnosis.suggested_method }}</span>
                    <span v-if="diagnosis.suggested_rss_url"> &middot; {{ diagnosis.suggested_rss_url }}</span>
                </p>
                <p class="mt-1 text-xs opacity-75">
                    job links: {{ diagnosis.signals.job_links ?? 0 }}
                    &middot; anchors: {{ diagnosis.signals.anchors ?? 0 }}
                    &middot; RSS feeds: {{ (diagnosis.signals.rss_feeds ?? []).length }}
                    <template v-if="diagnosis.signals.json_ld"> &middot; JSON-LD JobPosting</template>
                    <template v-if="diagnosis.signals.robots_disallowed"> &middot; robots.txt disallows</template>
                </p>
            </div>
            <button
                type="button"
                class="shrink-0 rounded p-1 opacity-60 hover:bg-white/40 hover:opacity-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-current"
                aria-label="Dismiss diagnosis"
                @click="$emit('dismiss')"
            >
                <svg class="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke-width="1.5" stroke="currentColor" aria-hidden="true">
                    <path stroke-linecap="round" stroke-linejoin="round" d="M6 18 18 6M6 6l12 12" />
                </svg>
            </button>
        </div>
    </div>
</template>
