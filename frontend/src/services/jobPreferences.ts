import api from './api';

export interface JobPreferences {
    countries: string[];
    titles: string[];
    keywords: string[];
    remote_types: string[];
    employment_types: string[];
    min_salary: number | null;
    salary_currency: string | null;
    experience_level: string | null;
    industries: string[];
    sponsorship_preference: string | null;
    min_match_score: number;
}

export async function fetchPreferences(): Promise<JobPreferences | null> {
    const { data } = await api.get<{ preferences: JobPreferences | null }>('/job-preferences');
    return data.preferences;
}

export async function savePreferences(payload: Partial<JobPreferences>): Promise<JobPreferences> {
    const { data } = await api.put<{ preferences: JobPreferences }>('/job-preferences', payload);
    return data.preferences;
}

export async function clearPreferences(): Promise<void> {
    await api.delete('/job-preferences');
}
