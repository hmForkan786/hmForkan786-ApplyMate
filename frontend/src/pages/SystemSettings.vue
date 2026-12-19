<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { adminService, type SystemSettingsPayload } from '@/services/admin';

type Settings = SystemSettingsPayload['settings'];

const loaded = ref<SystemSettingsPayload | null>(null);
const draft = ref<Settings>({ registration_enabled: true, recommended_min_score: 60 });
const saving = ref(false);
const error = ref('');
const success = ref('');

const canEdit = computed(() => loaded.value?.can_edit === true);
const changes = computed<Partial<Settings>>(() => {
    const current = loaded.value?.settings;
    if (!current) return {};
    const diff: Partial<Settings> = {};
    if (draft.value.registration_enabled !== current.registration_enabled) {
        diff.registration_enabled = draft.value.registration_enabled;
    }
    if (draft.value.recommended_min_score !== current.recommended_min_score) {
        diff.recommended_min_score = draft.value.recommended_min_score;
    }
    return diff;
});
const dirty = computed(() => Object.keys(changes.value).length > 0);

function label(key: string): string {
    return loaded.value?.definitions[key]?.label ?? key;
}

async function load(): Promise<void> {
    error.value = '';
    try {
        const { data } = await adminService.systemSettings();
        loaded.value = data;
        draft.value = { ...data.settings };
    } catch {
        error.value = 'Could not load system settings.';
    }
}

function reset(): void {
    if (loaded.value) draft.value = { ...loaded.value.settings };
    success.value = '';
    error.value = '';
}

async function save(): Promise<void> {
    if (!canEdit.value || !dirty.value || saving.value) return;
    saving.value = true;
    error.value = '';
    success.value = '';
    try {
        const { data } = await adminService.updateSystemSettings(changes.value);
        success.value = data.message;
        await load();
    } catch (err) {
        const response = (err as { response?: { data?: { message?: string; errors?: Record<string, string[]> } } }).response;
        const firstError = response?.data?.errors ? Object.values(response.data.errors)[0]?.[0] : undefined;
        error.value = firstError ?? response?.data?.message ?? 'Could not save settings.';
    } finally {
        saving.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="System Settings"
            description="Application-wide switches. Only a Super Admin can change them; every change is recorded in the audit log."
        />

        <section class="mt-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <p v-if="loaded && !canEdit" class="mb-4 rounded-lg bg-amber-50 px-3 py-2 text-xs text-amber-800">
                Read-only: only a Super Admin can change these settings.
            </p>

            <div v-if="loaded" class="divide-y divide-slate-100">
                <div class="flex items-center justify-between gap-6 py-4">
                    <div>
                        <p class="text-sm font-medium text-slate-800">{{ label('registration_enabled') }}</p>
                        <p class="mt-0.5 text-xs text-slate-500">
                            When off, the sign-up form is refused by the server. Existing accounts can still sign in.
                        </p>
                    </div>
                    <label class="relative inline-flex cursor-pointer items-center" :class="!canEdit && 'cursor-not-allowed opacity-60'">
                        <input
                            v-model="draft.registration_enabled"
                            type="checkbox"
                            class="peer sr-only"
                            :disabled="!canEdit"
                            aria-label="Allow new account registration"
                        />
                        <span class="h-6 w-11 rounded-full bg-slate-300 transition peer-checked:bg-emerald-500 peer-focus-visible:ring-2 peer-focus-visible:ring-emerald-300"></span>
                        <span class="absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow transition peer-checked:translate-x-5"></span>
                    </label>
                </div>

                <div class="py-4">
                    <div class="flex items-center justify-between gap-6">
                        <div>
                            <p class="text-sm font-medium text-slate-800">{{ label('recommended_min_score') }}</p>
                            <p class="mt-0.5 text-xs text-slate-500">
                                Jobs scoring at or above this value count as recommended on the dashboard.
                            </p>
                        </div>
                        <span class="w-16 text-right text-lg font-semibold text-emerald-700">{{ draft.recommended_min_score }}%</span>
                    </div>
                    <input
                        v-model.number="draft.recommended_min_score"
                        type="range"
                        min="0"
                        max="100"
                        step="5"
                        class="mt-3 w-full accent-emerald-500 disabled:opacity-60"
                        :disabled="!canEdit"
                        aria-label="Minimum match score for recommended jobs"
                    />
                </div>
            </div>

            <p v-else-if="error" class="text-sm text-rose-700">{{ error }}</p>
            <p v-else class="text-sm text-slate-500">Loading…</p>

            <div v-if="loaded" class="mt-4 flex flex-wrap items-center gap-3 border-t border-slate-100 pt-4">
                <button
                    type="button"
                    class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white transition hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-40"
                    :disabled="!canEdit || !dirty || saving"
                    @click="save"
                >{{ saving ? 'Saving…' : 'Save changes' }}</button>
                <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 disabled:opacity-40"
                    :disabled="!dirty || saving"
                    @click="reset"
                >Discard</button>
                <span v-if="dirty" class="text-xs text-amber-700">Unsaved changes</span>
                <span v-if="success" class="text-sm text-emerald-700">{{ success }}</span>
                <span v-if="error" class="text-sm text-rose-700">{{ error }}</span>
                <span v-if="loaded?.last_changed?.at" class="ml-auto text-xs text-slate-400">
                    Last changed {{ new Date(loaded.last_changed.at).toLocaleString() }}
                    <template v-if="loaded.last_changed.by"> by {{ loaded.last_changed.by }}</template>
                </span>
            </div>
        </section>
    </div>
</template>
