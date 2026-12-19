<script setup lang="ts">
/**
 * Symbol-only ApplyMate mark (A, orbital swoosh, airplane, briefcase).
 * Inline SVG so it scales crisply from 16px to hero sizes and needs no
 * network request. Decorative by default; pass a `label` for standalone use.
 */
withDefaults(defineProps<{ size?: number | string; label?: string }>(), {
    size: 32,
    label: '',
});
</script>

<template>
    <svg :width="size" :height="size" viewBox="0 0 1024 1024" role="img"
        :aria-label="label || undefined" :aria-hidden="label ? undefined : 'true'"
        class="shrink-0">
        <defs>
            <linearGradient id="am-bg" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stop-color="#0A2A9E" />
                <stop offset="0.45" stop-color="#123DB5" />
                <stop offset="0.78" stop-color="#3A18B8" />
                <stop offset="1" stop-color="#5914C8" />
            </linearGradient>
            <linearGradient id="am-a" x1="0" y1="0" x2="0.25" y2="1">
                <stop offset="0" stop-color="#FFFFFF" />
                <stop offset="1" stop-color="#DCE6FF" />
            </linearGradient>
            <linearGradient id="am-swoosh" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0" stop-color="#0AA9FF" />
                <stop offset="0.6" stop-color="#12D9F4" />
                <stop offset="1" stop-color="#9BFFF7" />
            </linearGradient>
            <linearGradient id="am-case" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stop-color="#FFFFFF" />
                <stop offset="1" stop-color="#8FE9FF" />
            </linearGradient>
        </defs>
        <rect width="1024" height="1024" rx="232" fill="url(#am-bg)" />
        <path d="M372 792 L512 258 L652 792" fill="none" stroke="url(#am-a)" stroke-width="118"
            stroke-linecap="round" stroke-linejoin="round" />
        <path d="M432 632 L592 632" stroke="url(#am-a)" stroke-width="96" stroke-linecap="round" />
        <path d="M262 640 C392 716 560 632 742 452 C560 610 402 690 292 636 Z" fill="url(#am-swoosh)" />
        <path d="M712 430 c34 -30 74 -46 112 -52 c-24 8 -44 22 -60 40 c-8 10 -18 18 -30 24 z" fill="#FFFFFF" />
        <path d="M700 438 l26 -6 l18 22 l-20 -6 l-12 14 l-4 -12 z" fill="#FFFFFF" />
        <rect x="430" y="618" width="164" height="118" rx="20" fill="url(#am-case)" />
        <path d="M478 618 v-26 a18 18 0 0 1 18 -18 h32 a18 18 0 0 1 18 18 v26" fill="none"
            stroke="#FFFFFF" stroke-width="18" />
        <rect x="492" y="664" width="40" height="30" rx="7" fill="#123DB5" />
    </svg>
</template>
