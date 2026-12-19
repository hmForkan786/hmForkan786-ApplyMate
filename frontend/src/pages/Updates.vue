<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { updateService, type InstallResult, type PreflightResult, type UpdateManifest, type UpdateStatus } from '@/services/updates';

const status = ref<UpdateStatus | null>(null);
const loading = ref(false);
const message = ref('');
const error = ref('');

const manifestPath = ref('');
const packagePath = ref('');
const manifestJson = ref('');
const preflight = ref<PreflightResult | null>(null);
const installResult = ref<InstallResult | null>(null);
const rollbackConfirmation = ref('');
const rollbackReason = ref('');
const uploadingPackage = ref(false);
const uploadProgress = ref(0);
const uploadedPackageName = ref('');
const packageFileInput = ref<HTMLInputElement | null>(null);
const manifestFileInput = ref<HTMLInputElement | null>(null);
const checkFileInput = ref<HTMLInputElement | null>(null);

const canInstall = computed(
    () => packagePath.value.trim() !== '' && manifestJson.value.trim() !== '' && !loading.value && !uploadingPackage.value,
);

const stateTone = computed(() => {
    const state = status.value?.state ?? '';
    if (['FAILED', 'RECOVERY_REQUIRED'].includes(state)) return 'bg-rose-100 text-rose-800';
    if (['ROLLING_BACK', 'ROLLED_BACK'].includes(state)) return 'bg-amber-100 text-amber-800';
    if (state === 'COMPLETED') return 'bg-emerald-100 text-emerald-800';
    return 'bg-slate-100 text-slate-700';
});

const canRollback = computed(
    () => status.value?.rollback_available === true && rollbackConfirmation.value === 'ROLLBACK' && !loading.value,
);

function describe(err: unknown, fallback: string): string {
    const response = (err as { response?: { data?: { message?: string; reason?: string; detail?: string } } }).response;
    return response?.data?.message ?? response?.data?.reason ?? response?.data?.detail ?? (err instanceof Error ? err.message : fallback);
}

function parseManifest(): UpdateManifest {
    if (!manifestJson.value.trim()) {
        throw new Error('Manifest JSON is empty — paste it below or use Browse… to load a manifest file.');
    }
    try {
        const parsed = JSON.parse(manifestJson.value) as UpdateManifest;
        if (!parsed || typeof parsed !== 'object' || !parsed.version || !parsed.sha256) {
            throw new Error('manifest requires version and sha256');
        }
        return parsed;
    } catch (err) {
        throw new Error(`Invalid manifest JSON: ${err instanceof Error ? err.message : 'parse error'}`, { cause: err });
    }
}

async function run(action: () => Promise<void>, label: string): Promise<void> {
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        await action();
    } catch (err) {
        error.value = describe(err, `${label} failed.`);
    } finally {
        loading.value = false;
    }
}

async function loadStatus(): Promise<void> {
    const { data } = await updateService.status();
    status.value = data;
}

async function check(manifest?: UpdateManifest): Promise<void> {
    await run(async () => {
        const { data } = await updateService.check(manifest ? undefined : manifestPath.value || undefined, manifest);
        message.value = `Check result: ${data.status ?? 'unknown'}`;
        await loadStatus();
    }, 'Update check');
}

function makeUploadId(): string {
    const cryptoObj = globalThis.crypto as Crypto | undefined;
    if (cryptoObj && typeof cryptoObj.randomUUID === 'function') {
        return cryptoObj.randomUUID();
    }
    return `upload-${Date.now()}-${Math.random().toString(36).slice(2, 12)}`;
}

async function onPackageFileChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;

    const CHUNK_SIZE = 1024 * 1024;
    const total = Math.max(1, Math.ceil(file.size / CHUNK_SIZE));
    const uploadId = makeUploadId();
    uploadingPackage.value = true;
    uploadProgress.value = 0;
    error.value = '';
    message.value = '';
    try {
        for (let index = 0; index < total; index += 1) {
            const form = new FormData();
            form.append('chunk', file.slice(index * CHUNK_SIZE, (index + 1) * CHUNK_SIZE), file.name);
            form.append('upload_id', uploadId);
            form.append('index', String(index));
            form.append('total', String(total));
            await updateService.uploadChunk(form);
            uploadProgress.value = Math.round(((index + 1) / total) * 100);
        }
        const { data } = await updateService.uploadComplete(uploadId, total, file.name);
        packagePath.value = data.path;
        uploadedPackageName.value = data.filename;
        message.value = `Package uploaded: ${data.filename} (${(data.size_bytes / 1024).toFixed(1)} KB) — SHA-256 ${data.sha256}`;
    } catch (err) {
        error.value = describe(err, 'Package upload failed.');
    } finally {
        uploadingPackage.value = false;
    }
}

async function onManifestFileChange(event: Event, runCheck: boolean): Promise<void> {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;

    error.value = '';
    message.value = '';
    try {
        manifestJson.value = await file.text();
        const parsed = parseManifest();
        if (runCheck) {
            await check(parsed);
        } else {
            message.value = `Manifest loaded: ${file.name}`;
        }
    } catch (err) {
        error.value = err instanceof Error ? err.message : 'Could not read the manifest file.';
    }
}

async function verify(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.verify(packagePath.value, parseManifest());
        message.value = data.verified ? 'Package integrity verified.' : `Rejected: ${data.reason}`;
    }, 'Verification');
}

async function runPreflight(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.preflight(parseManifest(), packagePath.value || undefined);
        preflight.value = data;
        message.value = data.ok ? 'Preflight passed.' : 'Preflight blocked the update.';
    }, 'Preflight');
}

async function install(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.install(packagePath.value, parseManifest());
        installResult.value = data;
        message.value = `Install result: ${data.status}`;
        await loadStatus();
    }, 'Install');
}

async function rollback(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.rollback(rollbackReason.value || undefined);
        message.value = data.status === 'rolled_back'
            ? `Rolled back to ${data.version}.`
            : `Rollback status: ${data.status}${data.reason ? ` (${data.reason})` : ''}`;
        rollbackConfirmation.value = '';
        await loadStatus();
    }, 'Rollback');
}

async function recover(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.recover();
        message.value = `Recovery result: ${data.status}`;
        await loadStatus();
    }, 'Recovery');
}

onMounted(() => run(loadStatus, 'Status load'));
</script>

<template>
    <div>
        <PageHeading
            title="Update Manager"
            description="Verify, stage, install, and roll back approved ApplyMate updates with a persistent recovery state."
        />

        <p v-if="message" class="mb-3 text-sm text-emerald-700">{{ message }}</p>
        <p v-if="error" class="mb-3 text-sm text-rose-700">{{ error }}</p>

        <section class="mb-6 rounded-xl border border-slate-200 p-4">
            <div class="flex flex-wrap items-center gap-3">
                <span class="rounded-full px-3 py-1 text-xs font-semibold" :class="stateTone">{{ status?.state ?? 'UNKNOWN' }}</span>
                <span class="text-sm text-slate-700">Current: <span class="font-mono">{{ status?.current_version ?? '—' }}</span></span>
                <span class="text-sm text-slate-700">Previous: <span class="font-mono">{{ status?.previous_version ?? '—' }}</span></span>
                <span class="text-sm" :class="status?.rollback_available ? 'text-emerald-700' : 'text-slate-500'">
                    Rollback {{ status?.rollback_available ? 'available' : 'unavailable' }}
                </span>
                <button class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm" :disabled="loading" @click="run(loadStatus, 'Status load')">Refresh</button>
                <button class="rounded-lg border border-slate-300 px-3 py-1.5 text-sm" :disabled="loading" @click="recover">Recover interrupted</button>
            </div>

            <p v-if="status?.error" class="mt-3 text-sm text-rose-700">Last error: {{ status.error }}</p>
            <p v-if="status?.action_required" class="mt-2 rounded-lg bg-rose-50 p-3 text-sm text-rose-800">
                Action required: {{ status.action_required }}
            </p>
            <details class="mt-3">
                <summary class="cursor-pointer text-xs font-medium text-slate-600">State metadata</summary>
                <pre class="mt-2 overflow-auto rounded-lg bg-slate-50 p-3 text-xs">{{ JSON.stringify(status?.metadata ?? {}, null, 2) }}</pre>
            </details>
        </section>

        <section class="mb-6 grid gap-4 lg:grid-cols-2">
            <div class="rounded-xl border border-slate-200 p-4">
                <h2 class="text-sm font-semibold text-slate-900">Check for updates</h2>
                <p class="mt-1 text-xs text-slate-500">Leave empty to use the configured release source or local manifest.</p>
                <div class="mt-3 flex gap-2">
                    <input v-model="manifestPath" class="block w-full min-w-0 flex-1 rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="C:\path\to\update-manifest.json" />
                    <button type="button" class="shrink-0 rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 disabled:opacity-50" :disabled="loading" @click="checkFileInput?.click()">
                        Browse…
                    </button>
                    <input ref="checkFileInput" type="file" accept=".json,application/json" class="hidden" @change="onManifestFileChange($event, true)" />
                </div>
                <button class="mt-3 rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="check()">
                    Check
                </button>
            </div>

            <div class="rounded-xl border border-slate-200 p-4">
                <h2 class="text-sm font-semibold text-slate-900">Rollback</h2>
                <p class="mt-1 text-xs text-slate-500">
                    Restores the previous application version. If the database schema changed, a verified pre-update recovery point is required.
                </p>
                <input v-model="rollbackReason" class="mt-3 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="Reason (optional)" />
                <div class="mt-3 flex flex-wrap items-end gap-3">
                    <label class="text-xs font-medium text-slate-600">
                        Type ROLLBACK
                        <input v-model="rollbackConfirmation" class="mt-1 block w-40 rounded-lg border border-slate-300 px-3 py-2 font-mono text-sm" placeholder="ROLLBACK" />
                    </label>
                    <button class="rounded-lg bg-amber-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="!canRollback" @click="rollback">
                        Roll back
                    </button>
                </div>
            </div>
        </section>

        <section class="rounded-xl border border-slate-200 p-4">
            <h2 class="text-sm font-semibold text-slate-900">Verified install</h2>
            <p class="mt-1 text-xs text-slate-500">
                Paste the approved release manifest and the verified package path. Installation is staged and activated only after verification.
            </p>
            <label class="mt-3 block text-xs font-medium text-slate-600">
                Package path
                <span class="mt-1 flex gap-2">
                    <input v-model="packagePath" class="block min-w-0 flex-1 rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="C:\path\to\applymate-update.zip" />
                    <button type="button" class="shrink-0 rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 disabled:opacity-50" :disabled="uploadingPackage" @click="packageFileInput?.click()">
                        {{ uploadingPackage ? 'Uploading…' : 'Browse…' }}
                    </button>
                    <input ref="packageFileInput" type="file" accept=".zip,application/zip" class="hidden" @change="onPackageFileChange" />
                </span>
            </label>
            <div v-if="uploadingPackage" class="mt-2">
                <div class="h-2 overflow-hidden rounded-full bg-slate-200">
                    <div class="h-full rounded-full bg-emerald-500 transition-all" :style="{ width: `${uploadProgress}%` }"></div>
                </div>
                <p class="mt-1 text-xs text-slate-500">Uploading package… {{ uploadProgress }}%</p>
            </div>
            <p v-else-if="uploadedPackageName" class="mt-2 text-xs text-emerald-700">
                Uploaded file: {{ uploadedPackageName }} — server path is filled in above.
            </p>
            <div class="mt-3 flex items-center justify-between">
                <span class="text-xs font-medium text-slate-600">Manifest JSON</span>
                <button type="button" class="rounded-lg border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 disabled:opacity-50" :disabled="loading" @click="manifestFileInput?.click()">
                    Browse manifest…
                </button>
                <input ref="manifestFileInput" type="file" accept=".json,application/json" class="hidden" @change="onManifestFileChange($event, false)" />
            </div>
            <textarea v-model="manifestJson" rows="8" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs" placeholder='{"version":"1.1.0","sha256":"...","size_bytes":123,"platform":"windows"}' />
            <div class="mt-3 flex flex-wrap gap-2">
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="!canInstall" @click="verify">Verify package</button>
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="!canInstall" @click="runPreflight">Preflight</button>
                <button class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="!canInstall" @click="install">Install staged update</button>
            </div>

            <div v-if="preflight" class="mt-4">
                <h3 class="text-xs font-semibold uppercase text-slate-500">Preflight</h3>
                <ul class="mt-2 space-y-1 text-xs">
                    <li v-for="(check, name) in preflight.checks" :key="name" :class="check.ok ? 'text-emerald-700' : 'text-rose-700'">
                        {{ check.ok ? 'PASS' : 'BLOCKED' }} — {{ name }}: {{ check.detail }}
                    </li>
                </ul>
            </div>

            <pre v-if="installResult" class="mt-4 overflow-auto rounded-lg bg-slate-50 p-3 text-xs">{{ JSON.stringify(installResult, null, 2) }}</pre>
        </section>
    </div>
</template>
