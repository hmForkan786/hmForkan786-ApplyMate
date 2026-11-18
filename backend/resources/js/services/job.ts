import api from './api';
import type { Job, PaginatedJobs } from '@/types/job';

export interface JobFilters {
    q?: string;
    title?: string;
    location?: string;
    remote_type?: string;
    employment_type?: string;
    sponsorship_status?: string;
    salary_min?: number;
    salary_max?: number;
    sort?: string;
    page?: number;
    per_page?: number;
}

export async function listJobs(filters: JobFilters = {}): Promise<PaginatedJobs> {
    const { data } = await api.get<PaginatedJobs>('/jobs', { params: filters });
    return data;
}

export async function getJob(id: number): Promise<Job> {
    const { data } = await api.get<{ job: Job }>(`/jobs/${id}`);
    return data.job;
}

export async function createJob(payload: Partial<Job>): Promise<Job> {
    const { data } = await api.post<{ job: Job }>('/jobs', payload);
    return data.job;
}

export async function updateJob(id: number, payload: Partial<Job>): Promise<Job> {
    const { data } = await api.put<{ job: Job }>(`/jobs/${id}`, payload);
    return data.job;
}

export async function deleteJob(id: number): Promise<void> {
    await api.delete(`/jobs/${id}`);
}

export async function listSavedJobs(): Promise<Job[]> {
    const { data } = await api.get<{ jobs: Job[] }>('/jobs/saved');
    return data.jobs;
}

export async function saveJob(id: number): Promise<void> {
    await api.post(`/jobs/${id}/save`);
}

export async function unsaveJob(id: number): Promise<void> {
    await api.delete(`/jobs/${id}/save`);
}
