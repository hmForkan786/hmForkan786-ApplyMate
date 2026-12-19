<script setup lang="ts">
import PageHeading from '@/components/common/PageHeading.vue';
import { RouterLink } from 'vue-router';
</script>

<template>
    <div>
        <PageHeading
            title="Settings"
            description="Manage your profile, AI provider, and application preferences."
        />
        <div class="grid gap-4 md:grid-cols-2">
            <RouterLink to="/profile" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition hover:border-emerald-300">
                <h2 class="text-base font-semibold text-slate-900">Profile</h2>
                <p class="mt-1 text-sm text-slate-500">Update your profile, education, experience, skills, and resumes.</p>
            </RouterLink>
            <RouterLink to="/ai-settings" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition hover:border-emerald-300">
                <h2 class="text-base font-semibold text-slate-900">AI settings</h2>
                <p class="mt-1 text-sm text-slate-500">Configure the AI provider, model, and credentials (admin).</p>
            </RouterLink>
            <RouterLink to="/preferences" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition hover:border-emerald-300">
                <h2 class="text-base font-semibold text-slate-900">Job preferences</h2>
                <p class="mt-1 text-sm text-slate-500">Manage titles, keywords, industries, salary, and sponsorship preferences.</p>
            </RouterLink>
            <RouterLink to="/notifications" class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm transition hover:border-emerald-300">
                <h2 class="text-base font-semibold text-slate-900">Notifications</h2>
                <p class="mt-1 text-sm text-slate-500">Open the inbox for saved-search job alerts, interview reminders and follow-ups.</p>
            </RouterLink>
        </div>
    </div>
</template>
