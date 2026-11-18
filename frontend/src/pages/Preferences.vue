<script setup lang="ts">
import { onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { fetchPreferences, savePreferences, clearPreferences } from '@/services/jobPreferences';

const loading = ref(true);
const saving = ref(false);
const error = ref('');
const success = ref('');

const countries = ref('');
const titles = ref('');
const keywords = ref('');
const remoteTypes = ref<string[]>([]);
const employmentTypes = ref('');
const minSalary = ref<number | null>(null);
const salaryCurrency = ref('');
const experienceLevel = ref('');
const industries = ref('');
const sponsorshipPreference = ref('');
const minMatchScore = ref(0);

function split(v: string): string[] {
    return v.split(',').map((s) => s.trim()).filter(Boolean);
}

async function load(): Promise<void> {
    loading.value = true;
    try {
        const p = await fetchPreferences();
        if (p) {
            countries.value = (p.countries ?? []).join(', ');
            titles.value = (p.titles ?? []).join(', ');
            keywords.value = (p.keywords ?? []).join(', ');
            remoteTypes.value = p.remote_types ?? [];
            employmentTypes.value = (p.employment_types ?? []).join(', ');
            minSalary.value = p.min_salary;
            salaryCurrency.value = p.salary_currency ?? '';
            experienceLevel.value = p.experience_level ?? '';
            industries.value = (p.industries ?? []).join(', ');
            sponsorshipPreference.value = p.sponsorship_preference ?? '';
            minMatchScore.value = p.min_match_score ?? 0;
        }
    } catch {
        error.value = 'Failed to load preferences.';
    } finally {
        loading.value = false;
    }
}

async function save(): Promise<void> {
    saving.value = true;
    error.value = '';
    success.value = '';
    try {
        await savePreferences({
            countries: split(countries.value),
            titles: split(titles.value),
            keywords: split(keywords.value),
            remote_types: remoteTypes.value,
            employment_types: split(employmentTypes.value),
            min_salary: minSalary.value,
            salary_currency: salaryCurrency.value || null,
            experience_level: experienceLevel.value || null,
            industries: split(industries.value),
            sponsorship_preference: sponsorshipPreference.value || null,
            min_match_score: minMatchScore.value,
        });
        success.value = 'Preferences saved.';
    } catch {
        error.value = 'Failed to save preferences.';
    } finally {
        saving.value = false;
    }
}

async function reset(): Promise<void> {
    try {
        await clearPreferences();
        countries.value = '';
        titles.value = '';
        keywords.value = '';
        remoteTypes.value = [];
        employmentTypes.value = '';
        minSalary.value = null;
        salaryCurrency.value = '';
        experienceLevel.value = '';
        industries.value = '';
        sponsorshipPreference.value = '';
        minMatchScore.value = 0;
        success.value = 'Preferences cleared.';
    } catch {
        error.value = 'Failed to clear preferences.';
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading title="Job Search Preferences" description="Personalize job discovery and recommendations." />

        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
            {{ error }}
        </p>
        <p v-if="success" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">
            {{ success }}
        </p>

        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading…</p>
        </div>

        <section v-else class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <div>
                    <label class="block text-sm font-medium text-slate-700">Target countries (comma-separated)</label>
                    <input v-model="countries" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Target titles (comma-separated)</label>
                    <input v-model="titles" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Keywords (comma-separated)</label>
                    <input v-model="keywords" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Industries (comma-separated)</label>
                    <input v-model="industries" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Employment types (comma-separated)</label>
                    <input v-model="employmentTypes" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Experience level</label>
                    <input v-model="experienceLevel" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Work mode</label>
                    <div class="mt-1.5 flex flex-wrap gap-3 text-sm">
                        <label v-for="m in ['remote','hybrid','on_site']" :key="m" class="flex items-center gap-1">
                            <input v-model="remoteTypes" type="checkbox" :value="m" class="rounded border-slate-300 text-emerald-500 focus:ring-emerald-500" />
                            {{ m }}
                        </label>
                    </div>
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Sponsorship preference</label>
                    <select v-model="sponsorshipPreference" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500">
                        <option value="">Any</option>
                        <option value="supported">Supported only</option>
                        <option value="any">Any (including unknown)</option>
                    </select>
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Minimum salary</label>
                    <input v-model.number="minSalary" type="number" min="0" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Salary currency</label>
                    <input v-model="salaryCurrency" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Minimum match score ({{ minMatchScore }}%)</label>
                    <input v-model.number="minMatchScore" type="range" min="0" max="100" step="5" class="mt-1.5 block w-full" />
                </div>
            </div>

            <div class="mt-5 flex gap-2">
                <button
                    type="button"
                    :disabled="saving"
                    class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400 disabled:opacity-60"
                    @click="save"
                >
                    {{ saving ? 'Saving…' : 'Save preferences' }}
                </button>
                <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 transition-colors hover:bg-slate-50"
                    @click="reset"
                >
                    Clear
                </button>
            </div>
        </section>
    </div>
</template>
