import api from './api';

export interface SavedSearch {
    id: number;
    user_id: number;
    name: string;
    criteria: Record<string, unknown> | null;
    alerts_enabled: boolean;
    alert_frequency_minutes: number;
    last_alerted_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface SavedSearchPayload {
    name: string;
    criteria?: Record<string, unknown> | null;
    alerts_enabled?: boolean;
    alert_frequency_minutes?: number;
}

export async function listSavedSearches(): Promise<SavedSearch[]> {
    const { data } = await api.get<{ saved_searches: SavedSearch[] }>('/saved-searches');
    return data.saved_searches ?? [];
}

export async function createSavedSearch(payload: SavedSearchPayload): Promise<SavedSearch> {
    const { data } = await api.post<{ saved_search: SavedSearch }>('/saved-searches', payload);
    return data.saved_search;
}

export async function updateSavedSearch(id: number, payload: Partial<SavedSearchPayload>): Promise<SavedSearch> {
    const { data } = await api.put<{ saved_search: SavedSearch }>(`/saved-searches/${id}`, payload);
    return data.saved_search;
}

export async function deleteSavedSearch(id: number): Promise<void> {
    await api.delete(`/saved-searches/${id}`);
}
