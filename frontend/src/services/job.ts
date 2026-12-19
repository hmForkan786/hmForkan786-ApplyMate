import api from './api';
import { serializeJobFilters } from './jobFilters';
import type { ApplicationAnalytics, Job, JobDetailResponse, PaginatedJobs, ReadinessResponse, RecommendedJobsResponse, WorkflowResponse } from '@/types/job';

export interface JobFilters {
    q?: string;
    title?: string;
    company?: string;
    location?: string;
    country?: string;
    remote_type?: string;
    employment_type?: string;
    sponsorship_status?: string;
    job_source_id?: number;
    salary_min?: number;
    salary_max?: number;
    min_match_score?: number;
    published_within_days?: number;
    sort?: string;
    page?: number;
    per_page?: number;
    use_preferences?: boolean;
    include_expired?: boolean;
}

export async function listJobs(filters: JobFilters = {}): Promise<PaginatedJobs> {
    const { data } = await api.get<PaginatedJobs>('/jobs', { params: serializeJobFilters(filters) });
    return data;
}

export async function listRecommendedJobs(filters: JobFilters = {}): Promise<RecommendedJobsResponse> {
    const { data } = await api.get<RecommendedJobsResponse>('/jobs/recommended', { params: serializeJobFilters(filters) });
    return data;
}

export async function getJob(id: number): Promise<Job> {
    const { data } = await api.get<JobDetailResponse>(`/jobs/${id}`);
    return data.job;
}

export async function getJobDetail(id: number): Promise<JobDetailResponse> {
    const { data } = await api.get<JobDetailResponse>(`/jobs/${id}`);
    return data;
}

export async function getJobReadiness(id: number, applicationId?: number): Promise<ReadinessResponse> {
    const { data } = await api.get<ReadinessResponse>(`/jobs/${id}/readiness`, {
        params: applicationId ? { application_id: applicationId } : undefined,
    });
    return data;
}

export async function getApplicationReadiness(id: number): Promise<ReadinessResponse> {
    const { data } = await api.get<ReadinessResponse>(`/applications/${id}/readiness`);
    return data;
}

export async function getJobWorkflow(id: number, applicationId?: number): Promise<WorkflowResponse> {
    const { data } = await api.get<WorkflowResponse>(`/jobs/${id}/workflow`, {
        params: applicationId ? { application_id: applicationId } : undefined,
    });
    return data;
}

export async function getApplicationWorkflow(id: number): Promise<WorkflowResponse> {
    const { data } = await api.get<WorkflowResponse>(`/applications/${id}/workflow`);
    return data;
}

export async function getApplicationAnalytics(params?: { from?: string; to?: string }): Promise<ApplicationAnalytics> {
    const { data } = await api.get<ApplicationAnalytics>('/analytics/applications', { params });
    return data;
}

export async function updateReadinessProgress(id: number, completedItems: string[]): Promise<void> {
    await api.post(`/applications/${id}/readiness`, { completed_items: completedItems });
}

export async function createJob(payload: Partial<Job>): Promise<{ job: Job; duplicate: boolean }> {
    const { data } = await api.post<{ job: Job; duplicate?: boolean }>('/jobs', payload);
    return { job: data.job, duplicate: data.duplicate === true };
}

export interface ExtractedJobLink {
    source_url: string;
    title: string | null;
    company_name: string | null;
    location: string | null;
    description: string | null;
    method: string;
}

export async function extractJobLink(url: string): Promise<ExtractedJobLink> {
    const { data } = await api.post<ExtractedJobLink>('/jobs/extract-link', { url });
    return data;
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
