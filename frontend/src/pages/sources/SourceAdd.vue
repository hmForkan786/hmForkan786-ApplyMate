<script setup lang="ts">
import { ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import DiagnosisPanel from '@/components/sources/DiagnosisPanel.vue';
import { createSource, diagnoseSource, errorText, validateWebsite, type SourceDiagnosis } from '@/services/jobSources';

const form = ref({
    website_url: '',
    website_name: '',
    category: '',
    country: '',
    notes: '',
    preferred_integration_method: 'NONE',
});
const loading = ref(false);
const error = ref('');
const message = ref('');
const validation = ref<Record<string, unknown> | null>(null);
const diagnosis = ref<SourceDiagnosis | null>(null);
const diagnosing = ref(false);

async function check(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        validation.value = await validateWebsite(form.value.website_url);
        if (!validation.value.ok) error.value = `Validation failed: ${String(validation.value.reason ?? 'unknown')}`;
    } catch (err) {
        error.value = errorText(err);
    } finally {
        loading.value = false;
    }
}

async function save(): Promise<void> {
    loading.value = true;
    error.value = '';
    message.value = '';
    diagnosis.value = null;
    diagnosing.value = false;
    try {
        const saved = await createSource({ ...form.value });
        message.value = 'Website saved as PENDING_REVIEW. Metadata can be edited at any time.';
        form.value = { website_url: '', website_name: '', category: '', country: '', notes: '', preferred_integration_method: 'NONE' };
        validation.value = null;
        // One-click add: report right away whether this source is usable.
        diagnosing.value = true;
        diagnosis.value = await diagnoseSource(saved.id);
    } catch (err) {
        error.value = errorText(err);
    } finally {
        diagnosing.value = false;
        loading.value = false;
    }
}
</script>

<template>
    <div>
        <PageHeading title="Add Website" description="Manual URL entry with SSRF-safe validation and optional metadata auto-fill." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>
        <div v-if="diagnosis" class="mb-4">
            <DiagnosisPanel :diagnosis="diagnosis" @dismiss="diagnosis = null" />
        </div>
        <p v-else-if="diagnosing" class="mb-4 text-sm text-slate-500">Checking the new source…</p>

        <form class="space-y-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm" @submit.prevent="save">
            <div>
                <label class="block text-sm font-medium text-slate-700">Website URL (required)</label>
                <input v-model="form.website_url" type="url" required class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
            </div>
            <div class="grid gap-4 sm:grid-cols-2">
                <div>
                    <label class="block text-sm font-medium text-slate-700">Website name</label>
                    <input v-model="form.website_name" type="text" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Category</label>
                    <input v-model="form.category" type="text" placeholder="Aggregator, NGO/UN, Academic…" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Country / region</label>
                    <input v-model="form.country" type="text" placeholder="GLOBAL or ISO code" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                </div>
                <div>
                    <label class="block text-sm font-medium text-slate-700">Preferred integration</label>
                    <select v-model="form.preferred_integration_method" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm">
                        <option value="NONE">Not selected</option>
                        <option value="OFFICIAL_API">Official API</option>
                        <option value="RSS_XML">RSS / Atom</option>
                        <option value="APPROVED_HTML">Approved HTML</option>
                        <option value="USER_JOB_URL">Single job URL</option>
                    </select>
                </div>
            </div>
            <div>
                <label class="block text-sm font-medium text-slate-700">Notes</label>
                <textarea v-model="form.notes" rows="3" class="mt-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm"></textarea>
            </div>
            <div class="flex gap-3">
                <button type="button" :disabled="loading || !form.website_url" class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium text-slate-700 disabled:opacity-50" @click="check">Validate URL</button>
                <button type="submit" :disabled="loading || !form.website_url" class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50">Save source</button>
            </div>
        </form>

        <pre v-if="validation" class="mt-4 overflow-x-auto rounded-lg bg-slate-900 p-4 text-xs text-slate-100">{{ JSON.stringify(validation, null, 2) }}</pre>
    </div>
</template>
