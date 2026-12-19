<script setup lang="ts">
import ApplyMateIcon from './ApplyMateIcon.vue';

/**
 * Full ApplyMate lockup: symbol plus wordmark.
 * `variant="dark"` is for dark backgrounds (sidebar); `light` for white cards.
 */
withDefaults(defineProps<{
    size?: number;
    variant?: 'light' | 'dark';
    showTagline?: boolean;
}>(), {
    size: 40,
    variant: 'light',
    showTagline: false,
});
</script>

<template>
    <span class="inline-flex items-center gap-3">
        <ApplyMateIcon :size="size" />
        <span class="flex flex-col leading-tight">
            <span class="font-semibold tracking-tight" :class="variant === 'dark' ? 'text-white' : 'text-slate-900'"
                :style="{ fontSize: `${Math.round(size * 0.45)}px` }">
                Apply<span class="text-[#12B8D9]">Mate</span>
            </span>
            <span v-if="showTagline" class="text-xs"
                :class="variant === 'dark' ? 'text-slate-300' : 'text-slate-500'">
                Your personal AI job assistant
            </span>
        </span>
    </span>
</template>
