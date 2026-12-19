import api from '@/services/api';

export type RestoreMode = 'full' | 'database' | 'files' | 'settings';

export interface BackupSummary {
    backup_id: string;
    status: string;
    format_version: string;
    application_version: string | null;
    archive_path: string;
    size_bytes: number;
    database_driver: string | null;
    file_count: number;
    verified_at: string | null;
    created_at: string;
}

export interface BackupStatus {
    destination: string;
    backup_count: number;
    total_bytes: number;
    verified_count: number;
    schedule_enabled: boolean;
    retention_enabled: boolean;
    encryption: { status: string; cipher: string | null; kdf: string | null; recovery_warning?: string };
}

export interface RestorePreview {
    valid: boolean;
    reason?: string;
    backup_id?: string | null;
    format_version?: string | null;
    schema_version?: number;
    application_version?: string | null;
    database_driver?: string | null;
    encryption?: string;
    components?: Record<string, string>;
    replaces?: string[];
    requires_confirmation?: boolean;
}

export interface BackupListResponse {
    data: {
        data: BackupSummary[];
        current_page: number;
        last_page: number;
        total: number;
    };
}

export interface BackupVerification {
    verified: boolean;
    error: string | null;
}

export interface RestoreResult {
    status: string;
    mode: RestoreMode;
    restored: string[];
    backup_id: string | null;
    safety_backup: string | null;
    database_tables: number | null;
}

export interface BackupCreateOptions {
    encrypt?: boolean;
    password?: string;
    destination?: string;
}

export interface BackupUploadCompleteResult {
    path: string;
    filename: string;
    size_bytes: number;
    sha256: string;
}

export const backupService = {
    list: () => api.get<BackupListResponse>('/backups'),
    status: () => api.get<BackupStatus>('/backups/status'),
    show: (backupId: string) => api.get<{ data: BackupSummary & { manifest: unknown; included_files: unknown } }>(`/backups/${backupId}`),
    create: (options: BackupCreateOptions = {}) => api.post<{ backup_id: string; archive_path: string; verification: BackupVerification; encrypted: boolean }>('/backups', options),
    verify: (path: string, password?: string) => api.post<BackupVerification>('/backups/verify', { path, password }),
    preview: (path: string, password?: string) => api.post<RestorePreview>('/backups/preview', { path, password }),
    restore: (path: string, mode: RestoreMode = 'full', password?: string) =>
        api.post<RestoreResult>('/backups/restore', { path, mode, confirm: 'RESTORE', password }),
    prune: () => api.post<{ applied: boolean; reason: string | null; candidates: Array<{ backup_id: string }> }>('/backups/prune', { confirm: 'PRUNE' }),
    import: (path: string, password?: string) => api.post<{ data: BackupSummary }>('/backups/import', { path, password }),
    uploadChunk: (form: FormData) =>
        api.post('/backups/upload-chunk', form, { headers: { 'Content-Type': 'multipart/form-data' } }),
    uploadComplete: (uploadId: string, total: number, filename?: string) =>
        api.post<BackupUploadCompleteResult>('/backups/upload-complete', { upload_id: uploadId, total, filename }),
    export: (backupId: string) => api.get<{ backup_id: string; export_path: string }>(`/backups/${backupId}/export`),
    download: (backupId: string) => api.get<Blob>(`/backups/${backupId}/download`, { responseType: 'blob' }),
};
