import api from '@/services/api';

export interface AuditEntry {
    id: number;
    event: string;
    actor_email: string | null;
    subject_type: string | null;
    subject_id: string | null;
    context: Record<string, unknown> | null;
    ip: string | null;
    created_at: string | null;
}

export interface AuditLogPage {
    data: {
        data: AuditEntry[];
        current_page: number;
        last_page: number;
        total: number;
    };
    events: string[];
}

export interface SystemSettingsPayload {
    settings: { registration_enabled: boolean; recommended_min_score: number };
    definitions: Record<string, { label: string; default: boolean | number }>;
    can_edit: boolean;
    last_changed: { at: string | null; by: string | null } | null;
}

export const adminService = {
    auditLogs: (params: { page?: number; event?: string }) =>
        api.get<AuditLogPage>('/admin/audit-logs', { params }),
    systemSettings: () => api.get<SystemSettingsPayload>('/admin/system-settings'),
    updateSystemSettings: (changes: Partial<SystemSettingsPayload['settings']>) =>
        api.put<{ message: string; settings: SystemSettingsPayload['settings'] }>('/admin/system-settings', changes),
};
