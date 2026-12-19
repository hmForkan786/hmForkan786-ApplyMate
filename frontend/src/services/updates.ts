import api from '@/services/api';

export interface UpdateManifest {
    version: string;
    sha256: string;
    size_bytes?: number;
    platform?: string;
    minimum_version?: string;
    package_path?: string;
    package_url?: string;
    requires_migration?: boolean;
    entrypoint?: string;
    files?: Array<{ path: string; sha256: string; size_bytes?: number }>;
    signature?: string;
    signature_algorithm?: string;
    key_id?: string;
    [key: string]: unknown;
}

export interface UpdateStatus {
    state: string;
    from_version: string | null;
    to_version: string | null;
    error: string | null;
    current_version: string;
    previous_version: string | null;
    rollback_available: boolean;
    recovery_required: boolean;
    action_required: string | null;
    metadata: Record<string, unknown>;
    managed_root: string;
}

export interface PreflightResult {
    ok: boolean;
    checks: Record<string, { ok: boolean; detail: string }>;
}

export interface InstallResult {
    status: string;
    version?: string;
    previous_version?: string | null;
    installed_to?: string;
    recovery_path?: string | null;
    reason?: string;
    detail?: string;
}

export interface RollbackResult {
    status: string;
    version?: string;
    from_version?: string;
    database_restored?: boolean;
    reason?: string;
}

export interface UploadCompleteResult {
    path: string;
    filename: string;
    size_bytes: number;
    sha256: string;
}

export const updateService = {
    status: () => api.get<UpdateStatus>('/updates/status'),
    check: (manifestPath?: string, manifest?: UpdateManifest) =>
        api.post('/updates/check', { manifest_path: manifestPath, manifest }),
    uploadChunk: (form: FormData) =>
        api.post('/updates/upload-chunk', form, { headers: { 'Content-Type': 'multipart/form-data' } }),
    uploadComplete: (uploadId: string, total: number, filename?: string) =>
        api.post<UploadCompleteResult>('/updates/upload-complete', { upload_id: uploadId, total, filename }),
    verify: (packagePath: string, manifest: UpdateManifest) =>
        api.post('/updates/verify', { package_path: packagePath, manifest }),
    preflight: (manifest: UpdateManifest, packagePath?: string) =>
        api.post<PreflightResult>('/updates/preflight', { manifest, package_path: packagePath }),
    download: (manifest: UpdateManifest, targetDirectory?: string) =>
        api.post<{ path: string }>('/updates/download', { manifest, target_directory: targetDirectory }),
    install: (packagePath: string, manifest: UpdateManifest) =>
        api.post<InstallResult>('/updates/install', { package_path: packagePath, manifest }),
    rollback: (reason?: string) => api.post<RollbackResult>('/updates/rollback', { reason, confirm: 'ROLLBACK' }),
    recover: () => api.post('/updates/recover'),
};
