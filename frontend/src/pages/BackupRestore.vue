<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { backupService, type BackupSummary, type BackupStatus, type RestoreMode, type RestorePreview } from '@/services/backup';

const backups = ref<BackupSummary[]>([]);
const loading = ref(false);
const message = ref('');
const error = ref('');
const selected = ref<BackupSummary | null>(null);
const restoreMode = ref<RestoreMode>('full');
const confirmation = ref('');
const importPath = ref('');
const status = ref<BackupStatus | null>(null);
const preview = ref<RestorePreview | null>(null);
const encrypt = ref(false);
const exportingId = ref('');
const importingFile = ref(false);
const importProgress = ref(0);
const importFileInput = ref<HTMLInputElement | null>(null);
const importPassword = ref('');
const importPasswordInput = ref<HTMLInputElement | null>(null);
const backupPassword = ref('');
const pruneConfirmation = ref('');

const canRestore = computed(() => selected.value !== null && confirmation.value === 'RESTORE' && !loading.value);

function describe(err: unknown, fallback: string): string {
    const response = (err as { response?: { data?: { message?: string; reason?: string } } }).response;
    const message = response?.data?.message;
    const reason = response?.data?.reason;
    if (message && reason && reason !== message) return `${message} (${reason})`;
    return message ?? reason ?? (err instanceof Error ? err.message : fallback);
}

function effectiveBackupPassword(): string {
    return importPassword.value || backupPassword.value;
}

function backupIsEncrypted(backup: BackupSummary): boolean {
    return /\.applymatebak$/i.test(backup.archive_path);
}

function requireBackupPassword(backup: BackupSummary): boolean {
    if (!backupIsEncrypted(backup) || effectiveBackupPassword() !== '') return true;
    error.value = 'This backup is encrypted — enter its password in the Password field above first.';
    message.value = '';
    importPasswordInput.value?.focus();
    return false;
}

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const [list, summary] = await Promise.all([backupService.list(), backupService.status()]);
        backups.value = list.data.data.data;
        status.value = summary.data;
    } catch (err) {
        error.value = describe(err, 'Unable to load backups.');
    } finally {
        loading.value = false;
    }
}

async function createBackup(): Promise<void> {
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await backupService.create({
            encrypt: encrypt.value,
            password: encrypt.value && backupPassword.value !== '' ? backupPassword.value : undefined,
        });
        message.value = `Backup verified: ${data.backup_id}${data.encrypted ? ' (encrypted)' : ''}`;
        backupPassword.value = '';
        await load();
    } catch (err) {
        error.value = describe(err, 'Backup failed.');
    } finally {
        loading.value = false;
    }
}

async function verifyBackup(backup: BackupSummary): Promise<void> {
    if (!requireBackupPassword(backup)) return;
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await backupService.verify(
            backup.archive_path,
            effectiveBackupPassword() !== '' ? effectiveBackupPassword() : undefined,
        );
        message.value = data.verified ? `Backup verified: ${backup.backup_id}` : `Verification failed: ${data.error}`;
    } catch (err) {
        error.value = describe(err, 'Verification failed.');
    } finally {
        loading.value = false;
    }
}

interface SaveFileHandleLike {
    name: string;
    createWritable: () => Promise<{
        write: (data: Blob) => Promise<void>;
        close: () => Promise<void>;
    }>;
}

type ShowSaveFilePicker = (options?: {
    suggestedName?: string;
    types?: Array<{ description?: string; accept: Record<string, string[]> }>;
}) => Promise<SaveFileHandleLike>;

async function describeBlobError(err: unknown, fallback: string): Promise<string> {
    const data = (err as { response?: { data?: unknown } })?.response?.data;
    if (data instanceof Blob) {
        try {
            const parsed = JSON.parse(await data.text()) as { message?: string; reason?: string };
            return parsed.message ?? parsed.reason ?? fallback;
        } catch {
            return fallback;
        }
    }
    return describe(err, fallback);
}

async function exportBackup(backup: BackupSummary): Promise<void> {
    if (exportingId.value) return;
    exportingId.value = backup.backup_id;
    error.value = '';
    message.value = '';
    try {
        const res = await backupService.download(backup.backup_id);
        const blob = res.data;
        const disposition = String(res.headers['content-disposition'] ?? '');
        const match = disposition.match(/filename="?([^";]+)"?/);
        const fileName = match?.[1] ?? backup.archive_path.split(/[\\/]/).pop() ?? `${backup.backup_id}.zip`;

        const picker = (window as unknown as { showSaveFilePicker?: ShowSaveFilePicker }).showSaveFilePicker;
        if (typeof picker === 'function') {
            try {
                const handle = await picker({
                    suggestedName: fileName,
                    types: [{
                        description: 'ApplyMate backup archive',
                        accept: { 'application/zip': ['.zip'], 'application/octet-stream': ['.applymatebak'] },
                    }],
                });
                const writable = await handle.createWritable();
                await writable.write(blob);
                await writable.close();
                message.value = `Backup saved as ${handle.name} in the location you selected.`;
            } catch (pickerErr) {
                if ((pickerErr as Error)?.name === 'AbortError') {
                    message.value = 'Export cancelled.';
                } else {
                    throw pickerErr;
                }
            }
        } else {
            const url = URL.createObjectURL(blob);
            const anchor = document.createElement('a');
            anchor.href = url;
            anchor.download = fileName;
            document.body.appendChild(anchor);
            anchor.click();
            anchor.remove();
            URL.revokeObjectURL(url);
            message.value = `Download started: ${fileName}`;
        }
    } catch (err) {
        error.value = await describeBlobError(err, 'Export failed.');
    } finally {
        exportingId.value = '';
    }
}

async function importBackup(): Promise<void> {
    if (/\.applymatebak$/i.test(importPath.value.trim()) && importPassword.value === '') {
        error.value = 'This is an encrypted backup — enter its password in the Password field first, then click Import.';
        message.value = '';
        importPasswordInput.value?.focus();
        return;
    }
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await backupService.import(
            importPath.value,
            importPassword.value !== '' ? importPassword.value : undefined,
        );
        message.value = `Imported: ${data.data.backup_id}`;
        importPath.value = '';
        importPassword.value = '';
        await load();
    } catch (err) {
        error.value = describe(err, 'Import failed.');
    } finally {
        loading.value = false;
    }
}

function makeUploadId(): string {
    const cryptoObj = globalThis.crypto as Crypto | undefined;
    if (cryptoObj && typeof cryptoObj.randomUUID === 'function') {
        return cryptoObj.randomUUID();
    }
    return `upload-${Date.now()}-${Math.random().toString(36).slice(2, 12)}`;
}

async function onImportFileChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;

    const CHUNK_SIZE = 1024 * 1024;
    const total = Math.max(1, Math.ceil(file.size / CHUNK_SIZE));
    const uploadId = makeUploadId();
    importingFile.value = true;
    importProgress.value = 0;
    error.value = '';
    message.value = '';
    try {
        for (let index = 0; index < total; index += 1) {
            const form = new FormData();
            form.append('chunk', file.slice(index * CHUNK_SIZE, (index + 1) * CHUNK_SIZE), file.name);
            form.append('upload_id', uploadId);
            form.append('index', String(index));
            form.append('total', String(total));
            await backupService.uploadChunk(form);
            importProgress.value = Math.round(((index + 1) / total) * 100);
        }
        const { data } = await backupService.uploadComplete(uploadId, total, file.name);
        importPath.value = data.path;
        if (/\.applymatebak$/i.test(data.filename)) {
            message.value = `Encrypted archive uploaded: ${data.filename} (${(data.size_bytes / 1024).toFixed(1)} KB) — enter its password below, then click Import.`;
            importPasswordInput.value?.focus();
        } else {
            message.value = `Archive uploaded: ${data.filename} (${(data.size_bytes / 1024).toFixed(1)} KB) — SHA-256 ${data.sha256}. Click Import to register it.`;
        }
    } catch (err) {
        error.value = describe(err, 'Archive upload failed.');
    } finally {
        importingFile.value = false;
    }
}

async function previewBackup(backup: BackupSummary): Promise<void> {
    if (!requireBackupPassword(backup)) return;
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await backupService.preview(
            backup.archive_path,
            effectiveBackupPassword() !== '' ? effectiveBackupPassword() : undefined,
        );
        preview.value = data;
        selected.value = backup;
        message.value = data.valid
            ? `Preview valid; replaces: ${(data.replaces ?? []).join(', ')}`
            : `Preview rejected: ${data.reason ?? 'unknown'}`;
    } catch (err) {
        error.value = describe(err, 'Preview failed.');
    } finally {
        loading.value = false;
    }
}

async function pruneBackups(): Promise<void> {
    if (pruneConfirmation.value !== 'PRUNE') return;
    loading.value = true;
    error.value = '';
    try {
        const { data } = await backupService.prune();
        message.value = data.applied
            ? `Pruned ${data.candidates.length} backup(s).`
            : `Prune not applied: ${data.reason ?? 'unknown'}`;
        pruneConfirmation.value = '';
        await load();
    } catch (err) {
        error.value = describe(err, 'Prune failed.');
    } finally {
        loading.value = false;
    }
}

async function restoreBackup(): Promise<void> {
    if (!selected.value) return;
    if (!requireBackupPassword(selected.value)) return;
    loading.value = true;
    error.value = '';
    message.value = '';
    try {
        const { data } = await backupService.restore(
            selected.value.archive_path,
            restoreMode.value,
            effectiveBackupPassword() !== '' ? effectiveBackupPassword() : undefined,
        );
        message.value = `Restored (${data.mode}): ${data.restored.join(', ')}`;
        confirmation.value = '';
        await load();
    } catch (err) {
        error.value = describe(err, 'Restore failed.');
    } finally {
        loading.value = false;
    }
}

onMounted(load);
</script>

<template>
    <div>
        <PageHeading
            title="Backup &amp; Restore"
            description="Create verified local backups and restore them with an explicit safety confirmation."
        />

        <div v-if="status" class="mb-4 rounded-xl border border-slate-200 bg-white p-4 text-xs text-slate-600">
            <span class="font-semibold text-slate-900">{{ status.backup_count }}</span> backups ·
            <span class="font-semibold text-slate-900">{{ formatBytes(status.total_bytes) }}</span> stored ·
            <span class="font-semibold text-slate-900">{{ status.verified_count }}</span> verified ·
            encryption: <span class="font-semibold">{{ status.encryption.status }}</span> ·
            schedule: <span class="font-semibold">{{ status.schedule_enabled ? 'enabled' : 'manual' }}</span>
            <p v-if="status.encryption.recovery_warning" class="mt-1 text-rose-700">{{ status.encryption.recovery_warning }}</p>
        </div>

        <div class="mb-6 flex flex-wrap items-end gap-3">
            <label class="text-xs font-medium text-slate-600">
                <input v-model="encrypt" type="checkbox" class="mr-1" />
                Encrypt backup
            </label>
            <label v-if="encrypt" class="text-xs font-medium text-slate-600">
                Password
                <input v-model="backupPassword" type="password" class="mt-1 block w-56 rounded-lg border border-slate-300 px-3 py-2 text-sm" />
            </label>
            <button class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="loading || (encrypt && backupPassword.length < 8)" @click="createBackup">
                Create verified backup
            </button>
            <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading" @click="load">
                Refresh
            </button>
            <div class="flex flex-wrap items-end gap-2">
                <label class="text-xs font-medium text-slate-600">
                    Import archive path
                    <input v-model="importPath" class="mt-1 block w-72 rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="C:\path\to\backup.zip" />
                </label>
                <button type="button" class="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 transition hover:border-emerald-500 hover:bg-emerald-50 hover:text-emerald-700 disabled:opacity-50" :disabled="importingFile || loading" @click="importFileInput?.click()">
                    {{ importingFile ? 'Uploading…' : 'Browse…' }}
                </button>
                <input ref="importFileInput" type="file" accept=".zip,.applymatebak,application/zip,application/octet-stream" class="hidden" @change="onImportFileChange" />
                <label class="text-xs font-medium text-slate-600">
                    Password (encrypted archives)
                    <input ref="importPasswordInput" v-model="importPassword" type="password" class="mt-1 block w-44 rounded-lg border border-slate-300 px-3 py-2 text-sm" placeholder="Optional" />
                </label>
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading || importingFile || importPath.trim() === ''" @click="importBackup">
                    Import
                </button>
            </div>
            <div v-if="importingFile" class="mt-2 w-full max-w-md">
                <div class="h-2 overflow-hidden rounded-full bg-slate-200">
                    <div class="h-full rounded-full bg-emerald-500 transition-all" :style="{ width: `${importProgress}%` }"></div>
                </div>
                <p class="mt-1 text-xs text-slate-500">Uploading archive… {{ importProgress }}%</p>
            </div>
        </div>

        <p v-if="message" class="mb-3 text-sm text-emerald-700">{{ message }}</p>
        <p v-if="error" class="mb-3 text-sm text-rose-700">{{ error }}</p>

        <div class="overflow-x-auto rounded-xl border border-slate-200">
            <table class="min-w-full divide-y divide-slate-200 text-sm">
                <thead class="bg-slate-50 text-left text-xs uppercase tracking-wide text-slate-500">
                    <tr>
                        <th class="px-4 py-3">Backup</th>
                        <th class="px-4 py-3">Status</th>
                        <th class="px-4 py-3">Driver</th>
                        <th class="px-4 py-3">Files</th>
                        <th class="px-4 py-3">Size</th>
                        <th class="px-4 py-3">Actions</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-slate-100 bg-white">
                    <tr v-for="backup in backups" :key="backup.backup_id">
                        <td class="px-4 py-3 font-mono text-xs">{{ backup.backup_id }}</td>
                        <td class="px-4 py-3">{{ backup.status }}</td>
                        <td class="px-4 py-3">{{ backup.database_driver ?? '—' }}</td>
                        <td class="px-4 py-3">{{ backup.file_count }}</td>
                        <td class="px-4 py-3">{{ formatBytes(backup.size_bytes) }}</td>
                        <td class="px-4 py-3">
                            <div class="flex flex-wrap gap-2">
                                <button class="rounded border border-slate-300 px-2 py-1 text-xs" @click="selected = backup">Restore</button>
                                <button class="rounded border border-slate-300 px-2 py-1 text-xs" @click="previewBackup(backup)">Preview</button>
                                <button class="rounded border border-slate-300 px-2 py-1 text-xs" @click="verifyBackup(backup)">Verify</button>
                                <button class="rounded border border-slate-300 px-2 py-1 text-xs disabled:opacity-50" :disabled="exportingId !== ''" @click="exportBackup(backup)">
                                    {{ exportingId === backup.backup_id ? 'Saving…' : 'Export' }}
                                </button>
                            </div>
                        </td>
                    </tr>
                    <tr v-if="backups.length === 0">
                        <td colspan="6" class="px-4 py-6 text-center text-slate-500">No backups recorded yet.</td>
                    </tr>
                </tbody>
            </table>
        </div>

        <section v-if="selected" class="mt-6 rounded-xl border border-amber-300 bg-amber-50 p-4">
            <h2 class="text-sm font-semibold text-amber-900">Restore confirmation</h2>
            <p class="mt-1 text-xs text-amber-800">
                Restoring overwrites the selected scope. A safety backup is created automatically before database restore.
                Type <span class="font-mono font-semibold">RESTORE</span> to confirm: <span class="font-mono">{{ selected.backup_id }}</span>
            </p>
            <p v-if="backupIsEncrypted(selected)" class="mt-2 text-xs font-medium text-amber-900">
                This backup is encrypted — make sure its password is entered in the Password field above.
            </p>
            <div class="mt-3 flex flex-wrap items-end gap-3">
                <label class="text-xs font-medium text-amber-900">
                    Scope
                    <select v-model="restoreMode" class="mt-1 block rounded-lg border border-amber-300 px-3 py-2 text-sm">
                        <option value="full">Full</option>
                        <option value="database">Database only</option>
                        <option value="files">User files only</option>
                        <option value="settings">Settings only</option>
                    </select>
                </label>
                <label class="text-xs font-medium text-amber-900">
                    Confirmation
                    <input v-model="confirmation" class="mt-1 block w-48 rounded-lg border border-amber-300 px-3 py-2 text-sm font-mono" placeholder="RESTORE" />
                </label>
                <button class="rounded-lg bg-rose-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" :disabled="!canRestore" @click="restoreBackup">
                    Restore selected backup
                </button>
                <button class="rounded-lg border border-amber-300 px-4 py-2 text-sm font-medium" @click="selected = null; confirmation = ''">
                    Cancel
                </button>
            </div>
        </section>

        <section v-if="preview" class="mt-6 rounded-xl border border-slate-200 bg-white p-4">
            <h2 class="text-sm font-semibold text-slate-900">Restore preview</h2>
            <p class="mt-1 text-xs text-slate-600">
                {{ preview.valid ? `Valid backup ${preview.backup_id}` : `Rejected: ${preview.reason ?? 'unknown'}` }}
            </p>
            <p v-if="preview.valid" class="mt-1 text-xs text-slate-500">
                Format {{ preview.format_version }} · schema {{ preview.schema_version }} ·
                encryption {{ preview.encryption ?? 'none' }} · replaces {{ (preview.replaces ?? []).join(', ') }}
            </p>
        </section>

        <section v-if="status?.retention_enabled" class="mt-6 rounded-xl border border-slate-200 bg-white p-4">
            <h2 class="text-sm font-semibold text-slate-900">Retention</h2>
            <p class="mt-1 text-xs text-slate-600">
                Retention is enabled. Pruning requires explicit confirmation and only removes expired backups.
            </p>
            <div class="mt-3 flex flex-wrap items-end gap-3">
                <label class="text-xs font-medium text-slate-600">
                    Confirmation
                    <input v-model="pruneConfirmation" class="mt-1 block w-40 rounded-lg border border-slate-300 px-3 py-2 text-sm font-mono" placeholder="PRUNE" />
                </label>
                <button class="rounded-lg border border-slate-300 px-4 py-2 text-sm font-medium disabled:opacity-50" :disabled="loading || pruneConfirmation !== 'PRUNE'" @click="pruneBackups">
                    Prune expired backups
                </button>
            </div>
        </section>
    </div>
</template>
