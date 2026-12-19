import api from './api';

/**
 * Minimal job shape returned by the notification API's eager-loaded
 * `job_listing` relation. The inbox deliberately uses only these fields.
 */
export interface NotificationJob {
    id: number;
    title: string;
    company_name: string;
    location?: string | null;
    country?: string | null;
    remote_type?: 'remote' | 'on_site' | 'hybrid' | null;
    source?: { name?: string } | null;
}

export interface NotificationItem {
    id: number;
    user_id?: number;
    type: string;
    title: string;
    message: string;
    application_id?: number | null;
    job_listing_id: number | null;
    dedup_key?: string | null;
    read_at: string | null;
    created_at: string;
    updated_at?: string;
    job_listing?: NotificationJob | null;
}

export interface NotificationPage {
    data: NotificationItem[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from: number | null;
    to: number | null;
}

/**
 * Thin client for the existing owner-scoped notification APIs.
 * No notification is created, sent or persisted from the frontend.
 */
export async function listNotifications(page = 1): Promise<NotificationPage> {
    const { data } = await api.get<NotificationPage>('/notifications', { params: { page } });
    return data;
}

export async function getUnreadNotificationCount(): Promise<number> {
    const { data } = await api.get<{ unread: number }>('/notifications/unread-count');
    return data.unread ?? 0;
}

export async function markNotificationRead(id: number): Promise<NotificationItem> {
    const { data } = await api.patch<{ notification: NotificationItem }>(`/notifications/${id}/read`);
    return data.notification;
}

export async function markAllNotificationsRead(): Promise<void> {
    await api.post('/notifications/read-all');
}
