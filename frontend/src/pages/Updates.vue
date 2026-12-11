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

async function check(): Promise<void> {
    await run(async () => {
        const { data } = await updateService.check(manifestPath.value || undefined);
        message.value = `Check result: ${data.status ?? 'unknown'}`;
        await loadStatus();
    }, 'Update check');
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
                <input v-model="manifestPath" class="mt-3 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="C:\path\to\update-manifest.json" />
                <button class="mt-3 rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="check">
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
                <input v-model="packagePath" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="C:\path\to\applymate-update.zip" />
            </label>
            <label class="mt-3 block text-xs font-medium text-slate-600">
                Manifest JSON
                <textarea v-model="manifestJson" rows="8" class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 font-mono text-xs" placeholder='{"version":"1.1.0","sha256":"...","size_bytes":123,"platform":"windows"}' />
            </label>
            <div class="mt-3 flex flex-wrap gap-2">
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="verify">Verify package</button>
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="runPreflight">Preflight</button>
                <button class="rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading" @click="install">Install staged update</button>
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
