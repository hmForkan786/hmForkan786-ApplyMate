import api from './api';
import type { Application, ApplicationStatus } from '@/types/application';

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
