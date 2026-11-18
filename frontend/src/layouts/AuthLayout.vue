<script setup lang="ts">
/**
 * Minimal centered shell for the login/register pages.
 * Visually consistent with the app's slate/emerald design language.
 */
</script>

<template>
    <div class="flex min-h-screen items-center justify-center bg-slate-50 px-4 py-12 text-slate-800">
        <div class="w-full max-w-md">
            <!-- Brand -->
            <div class="mb-8 flex items-center justify-center gap-3">
                <span
                    class="flex h-10 w-10 items-center justify-center rounded-lg bg-emerald-500 text-sm font-bold text-slate-900"
                    aria-hidden="true"
                >
                    AM
                </span>
                <div>
                    <p class="text-lg font-semibold text-slate-900">ApplyMate</p>
                    <p class="text-xs text-slate-500">Your Personal AI Job Assistant</p>
                </div>
            </div>

            <div class="rounded-xl border border-slate-200 bg-white p-6 shadow-sm sm:p-8">
                <router-view />
            </div>
        </div>
    </div>
</template>
