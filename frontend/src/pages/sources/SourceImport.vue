<script setup lang="ts">
import { ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import {
    MAX_IMPORT_BYTES, confirmImport, downloadReport, downloadTemplate, errorText, previewImport,
    type ImportPreview, type PreviewEntry,
} from '@/services/jobSources';

const file = ref<File | null>(null);
const sheet = ref('');
const preview = ref<ImportPreview | null>(null);
const previewing = ref(false);
const confirming = ref(false);
const downloading = ref<string | null>(null);
const error = ref('');
const message = ref('');
const fileInput = ref<HTMLInputElement | null>(null);

const rejectionReasons: Record<string, string> = {
    unsupported_extension: 'Only .csv and .xlsx files are supported.',
    invalid_mime: 'The file type is not a valid CSV or XLSX document.',
    file_too_large: 'The file exceeds the 10 MB limit.',
    unreadable_file: 'The CSV file could not be read.',
    unreadable_xlsx: 'The XLSX file is not a valid Excel workbook.',
    sheet_missing: 'The requested worksheet was not found in the workbook.',
    sheet_not_found: 'The requested worksheet was not found in the workbook.',
    invalid_xlsx_xml: 'The workbook contains invalid XML and could not be read.',
    zip_bomb_suspected: 'The workbook expands beyond the allowed size limit.',
    too_many_rows: 'The file has more than 5,000 rows.',
};

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function onFileChange(event: Event): void {
    const input = event.target as HTMLInputElement;
    file.value = input.files?.[0] ?? null;
    preview.value = null;
    error.value = '';
    message.value = '';
}

function rows(list: PreviewEntry[] | undefined): PreviewEntry[] {
    return list ?? [];
}

function cell(row: PreviewEntry, key: string): string {
    return String(row.normalized?.[key] ?? '');
}

function resetFile(): void {
    file.value = null;
    if (fileInput.value) fileInput.value.value = '';
}

async function previewFile(): Promise<void> {
    const selected = file.value;
    if (!selected) {
        error.value = 'Choose a .csv or .xlsx file first.';
        return;
    }
    if (!/\.(csv|xlsx)$/i.test(selected.name)) {
        error.value = 'Only .csv and .xlsx files are supported.';
        return;
    }
    if (selected.size > MAX_IMPORT_BYTES) {
        error.value = `This file is too large (${formatBytes(selected.size)}; ${selected.size.toLocaleString()} bytes). The maximum supported size is 10 MB.`;
        return;
    }
    previewing.value = true;
    error.value = '';
    message.value = '';
    try {
        const result = await previewImport(selected, sheet.value.trim() || undefined);
        preview.value = result;
        if (!result.ok) {
            const detail = rejectionReasons[result.reason ?? ''] ?? result.reason ?? 'unknown reason';
            error.value = `Import rejected: ${detail}`;
        }
    } catch (err) {
        preview.value = null;
        error.value = errorText(err);
    } finally {
        previewing.value = false;
    }
}

async function confirm(): Promise<void> {
    if (!preview.value) return;
    confirming.value = true;
    error.value = '';
    message.value = '';
    try {
        const result = await confirmImport(rows(preview.value.valid));
        message.value = `${result.created} source(s) saved with PENDING_REVIEW status. No source was enabled or crawled.`;
        preview.value = null;
        sheet.value = '';
        resetFile();
    } catch (err) {
        error.value = errorText(err);
    } finally {
        confirming.value = false;
    }
}

async function template(format: 'csv' | 'xlsx'): Promise<void> {
    downloading.value = format;
    error.value = '';
    message.value = '';
    try {
        const filename = await downloadTemplate(format);
        message.value = `${format.toUpperCase()} template download started: ${filename}. Check your Downloads folder.`;
    } catch (err) {
        error.value = errorText(err);
    } finally {
        downloading.value = null;
    }
}

async function report(format: 'csv' | 'xlsx'): Promise<void> {
    if (!preview.value) return;
    const action = `report-${format}`;
    downloading.value = action;
    error.value = '';
    message.value = '';
    try {
        const filename = await downloadReport(preview.value, format);
        message.value = `${format.toUpperCase()} report download started: ${filename}. Check your Downloads folder.`;
    } catch (err) {
        error.value = errorText(err);
    } finally {
        downloading.value = null;
    }
}
</script>

<template>
    <div>
        <PageHeading title="Import Excel / CSV" description="Deterministic preview first. Nothing is persisted until you explicitly confirm." />
        <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <p v-if="message" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">{{ message }}</p>

        <div class="mb-4 flex flex-wrap items-center gap-3">
            <button type="button" :disabled="downloading !== null"
                class="text-sm font-medium text-emerald-700 hover:underline disabled:opacity-50" @click="template('csv')">
                {{ downloading === 'csv' ? 'Downloading CSV template…' : 'Download CSV template' }}
            </button>
            <button type="button" :disabled="downloading !== null"
                class="text-sm font-medium text-emerald-700 hover:underline disabled:opacity-50" @click="template('xlsx')">
                {{ downloading === 'xlsx' ? 'Downloading XLSX template…' : 'Download XLSX template' }}
            </button>
        </div>

        <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
            <form class="space-y-4" @submit.prevent="previewFile">
                <div>
                    <label for="source-file" class="block text-sm font-medium text-slate-700">Source file (.csv or .xlsx, max 10 MB)</label>
                    <input id="source-file" ref="fileInput" type="file" accept=".csv,.xlsx" class="mt-2 block text-sm" @change="onFileChange" />
                    <p v-if="file" class="mt-1 text-xs text-slate-500">Selected: {{ file.name }} ({{ formatBytes(file.size) }})</p>
                </div>
                <div>
                    <label for="source-sheet" class="block text-sm font-medium text-slate-700">Sheet name (XLSX only, optional)</label>
                    <input id="source-sheet" v-model="sheet" type="text" placeholder="Sources" class="mt-2 rounded-lg border border-slate-300 px-3 py-2 text-sm" />
                </div>
                <button type="submit" :disabled="previewing || confirming"
                    class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50">
                    {{ previewing ? 'Checking file…' : 'Preview file' }}
                </button>
            </form>
        </section>

        <div v-if="preview?.ok" class="mt-6 space-y-5">
            <div class="flex flex-wrap items-center gap-3 text-sm">
                <span class="rounded-full bg-emerald-50 px-3 py-1 text-emerald-700">Valid: {{ preview.counts.valid }}</span>
                <span class="rounded-full bg-amber-50 px-3 py-1 text-amber-700">Duplicates: {{ preview.counts.duplicates }}</span>
                <span class="rounded-full bg-red-50 px-3 py-1 text-red-700">Invalid: {{ preview.counts.invalid }}</span>
                <button type="button" :disabled="downloading !== null" class="text-emerald-700 hover:underline disabled:opacity-50" @click="report('csv')">
                    {{ downloading === 'report-csv' ? 'Preparing CSV report…' : 'Download CSV report' }}
                </button>
                <button type="button" :disabled="downloading !== null" class="text-emerald-700 hover:underline disabled:opacity-50" @click="report('xlsx')">
                    {{ downloading === 'report-xlsx' ? 'Preparing XLSX report…' : 'Download XLSX report' }}
                </button>
            </div>

            <section v-for="group in [
                { key: 'valid', title: 'Valid rows', list: rows(preview.valid) },
                { key: 'duplicates', title: 'Duplicate rows', list: rows(preview.duplicates) },
                { key: 'invalid', title: 'Invalid rows', list: rows(preview.invalid) },
            ]" :key="group.key" class="overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm">
                <h2 class="px-5 pt-4 text-base font-semibold text-slate-900">{{ group.title }}</h2>
                <table class="mt-3 min-w-full divide-y divide-slate-200 text-sm">
                    <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                        <tr><th class="px-5 py-3">Row</th><th class="px-5 py-3">Name</th><th class="px-5 py-3">URL</th><th class="px-5 py-3">Reason</th></tr>
                    </thead>
                    <tbody class="divide-y divide-slate-100">
                        <tr v-for="row in group.list" :key="`${group.key}-${row.row}`">
                            <td class="px-5 py-3">{{ row.row }}</td>
                            <td class="px-5 py-3">{{ cell(row, 'name') }}</td>
                            <td class="px-5 py-3">{{ cell(row, 'canonical_url') || '—' }}</td>
                            <td class="px-5 py-3 text-slate-500">{{ row.reason ?? '—' }}</td>
                        </tr>
                        <tr v-if="!group.list.length"><td colspan="4" class="px-5 py-4 text-center text-slate-500">None</td></tr>
                    </tbody>
                </table>
            </section>

            <button type="button" :disabled="previewing || confirming || !preview.counts.valid"
                class="rounded-lg bg-emerald-600 px-5 py-2.5 text-sm font-medium text-white disabled:opacity-50"
                @click="confirm">
                {{ confirming ? 'Importing…' : `Confirm import of ${preview.counts.valid} source(s)` }}
            </button>
        </div>
    </div>
</template>
