import api from './api';
import type { Application, ApplicationStatus, ExecutionResponse } from '@/types/application';

export async function listApplications(params: {
    status?: string;
    q?: string;
    sort?: string;
    page?: number;
    per_page?: number;
} = {}): Promise<{ data: Application[]; current_page: number; last_page: number; total: number }> {
    const { data } = await api.get('/applications', { params });
    return data;
}

export async function getApplication(id: number): Promise<Application> {
    const { data } = await api.get<{ application: Application }>(`/applications/${id}`);
    return data.application;
}

export async function createApplication(payload: {
    job_listing_id: number;
    resume_id?: number | null;
    status?: ApplicationStatus;
    cover_letter?: string | null;
    notes?: string | null;
    source?: string | null;
    external_application_url?: string | null;
}): Promise<Application> {
    const { data } = await api.post<{ application: Application }>('/applications', payload);
    return data.application;
}

export async function updateApplication(id: number, payload: Partial<Application>): Promise<Application> {
    const { data } = await api.put<{ application: Application }>(`/applications/${id}`, payload);
    return data.application;
}

export async function deleteApplication(id: number): Promise<void> {
    await api.delete(`/applications/${id}`);
}

export async function updateApplicationStatus(id: number, status: ApplicationStatus, notes?: string): Promise<Application> {
    const { data } = await api.patch<{ application: Application }>(`/applications/${id}/status`, {
        status,
        notes,
    });
    return data.application;
}

export async function exportApplicationDocument(
    id: number,
    kind: 'cover-letter' | 'resume',
    format: 'pdf' | 'docx',
): Promise<Blob> {
    const path = kind === 'cover-letter'
        ? `/applications/${id}/export/cover-letter/${format}`
        : `/applications/${id}/export/resume/${format}`;
    const { data } = await api.get<Blob>(path, { responseType: 'blob' });
    return data;
}

// Interview preparation
export async function fetchInterviewPrep(id: number): Promise<any> {
    const { data } = await api.get(`/applications/${id}/interview-preparation`);
    return data.preparation;
}
export async function generateInterviewPrep(id: number): Promise<any> {
    const { data } = await api.post(`/applications/${id}/interview-preparation`, {});
    return data.preparation;
}
export async function saveInterviewPrep(id: number, payload: any): Promise<any> {
    const { data } = await api.patch(`/applications/${id}/interview-preparation`, payload);
    return data.preparation;
}

// Follow-up draft
export async function fetchFollowUp(id: number): Promise<any> {
    const { data } = await api.get(`/applications/${id}/follow-up`);
    return data.draft;
}
export async function generateFollowUp(id: number): Promise<any> {
    const { data } = await api.post(`/applications/${id}/follow-up`, {});
    return data.draft;
}
export async function saveFollowUp(id: number, payload: any): Promise<any> {
    const { data } = await api.patch(`/applications/${id}/follow-up`, payload);
    return data.draft;
}

// Application preparation
export async function fetchPreparation(applicationId: number): Promise<any> {
    const { data } = await api.get(`/applications/${applicationId}/preparation`);
    return data.preparation;
}
export async function prepareApplication(applicationId: number): Promise<any> {
    const { data } = await api.post(`/applications/${applicationId}/preparation`, {});
    return data.preparation;
}
export async function regeneratePreparation(applicationId: number): Promise<any> {
    const { data } = await api.post(`/applications/${applicationId}/preparation/regenerate`, {});
    return data.preparation;
}
export async function savePreparation(applicationId: number, content: any, notes?: string): Promise<any> {
    const { data } = await api.patch(`/applications/${applicationId}/preparation`, { content, notes });
    return data.preparation;
}

// Execution assistant (guided, manual-only)
export async function getExecution(applicationId: number): Promise<ExecutionResponse> {
    const { data } = await api.get<ExecutionResponse>(`/applications/${applicationId}/execution`);
    return data;
}

export async function prepareExecution(applicationId: number): Promise<ExecutionResponse> {
    const { data } = await api.post<ExecutionResponse>(`/applications/${applicationId}/execution/prepare`, {});
    return data;
}

export async function reviewExecution(applicationId: number, payload: {
    field_mapping?: Record<string, any>;
    manual_notes?: string | null;
    manual_actions_required?: string[];
}): Promise<ExecutionResponse> {
    const { data } = await api.patch<ExecutionResponse>(`/applications/${applicationId}/execution`, payload);
    return data;
}

export async function confirmExecution(applicationId: number, payload: {
    explicit_user_confirmation: boolean;
    outcome: 'submitted' | 'failed' | 'awaiting_user_action' | 'unknown';
    evidence?: string | null;
    evidence_type?: string | null;
    error?: string | null;
}): Promise<ExecutionResponse> {
    const { data } = await api.post<ExecutionResponse>(`/applications/${applicationId}/execution/confirm`, payload);
    return data;
}
