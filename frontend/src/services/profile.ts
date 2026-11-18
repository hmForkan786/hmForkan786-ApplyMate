import api from './api';
import type {
    Education,
    Experience,
    ProfileData,
    ProfileResponse,
    Resume,
} from '@/types/profile';

export async function fetchProfile(): Promise<ProfileResponse> {
    const { data } = await api.get<ProfileResponse>('/profile');
    return data;
}

export async function updateProfile(payload: {
    name?: string;
    email?: string;
    phone?: string | null;
    location?: string | null;
    country?: string | null;
    summary?: string | null;
    skills?: string[];
}): Promise<ProfileResponse> {
    const { data } = await api.put<ProfileResponse>('/profile', payload);
    return data;
}

export async function addSkill(skill: string): Promise<string[]> {
    const { data } = await api.post<{ skills: string[] }>('/profile/skills', { skill });
    return data.skills;
}

export async function removeSkill(skill: string): Promise<string[]> {
    const { data } = await api.delete<{ skills: string[] }>(
        `/profile/skills/${encodeURIComponent(skill)}`,
    );
    return data.skills;
}

// Education
export async function createEducation(payload: Partial<Education>): Promise<Education> {
    const { data } = await api.post<{ education: Education }>('/profile/educations', payload);
    return data.education;
}
export async function updateEducation(id: number, payload: Partial<Education>): Promise<Education> {
    const { data } = await api.put<{ education: Education }>(`/profile/educations/${id}`, payload);
    return data.education;
}
export async function deleteEducation(id: number): Promise<void> {
    await api.delete(`/profile/educations/${id}`);
}

// Experience
export async function createExperience(payload: Partial<Experience>): Promise<Experience> {
    const { data } = await api.post<{ experience: Experience }>('/profile/experiences', payload);
    return data.experience;
}
export async function updateExperience(id: number, payload: Partial<Experience>): Promise<Experience> {
    const { data } = await api.put<{ experience: Experience }>(`/profile/experiences/${id}`, payload);
    return data.experience;
}
export async function deleteExperience(id: number): Promise<void> {
    await api.delete(`/profile/experiences/${id}`);
}

// Resumes
export async function listResumes(): Promise<Resume[]> {
    const { data } = await api.get<{ resumes: Resume[] }>('/profile/resumes');
    return data.resumes;
}
export async function uploadResume(file: File): Promise<Resume> {
    const form = new FormData();
    form.append('file', file);
    const { data } = await api.post<{ resume: Resume }>('/profile/resumes', form, {
        headers: { 'Content-Type': 'multipart/form-data' },
    });
    return data.resume;
}
export async function deleteResume(id: number): Promise<void> {
    await api.delete(`/profile/resumes/${id}`);
}
const API_ROOT = (import.meta.env.VITE_API_URL as string | undefined) ?? '';

export function resumeDownloadUrl(id: number): string {
    return `${API_ROOT}/api/v1/profile/resumes/${id}/download`;
}

export async function analyzeResume(resumeId: number): Promise<any> {
    const { data } = await api.post('/profile/resume-analysis/analyze', { resume_id: resumeId });
    return data.analysis;
}
export async function fetchLatestAnalysis(): Promise<any> {
    const { data } = await api.get('/profile/resume-analysis/latest');
    return data.analysis;
}
export async function fetchAnalysisHistory(): Promise<any[]> {
    const { data } = await api.get('/profile/resume-analysis/history');
    return data.analyses ?? [];
}
export async function applySuggestions(suggestions: any[]): Promise<void> {
    await api.post('/profile/resume-analysis/apply-suggestions', { suggestions });
}
