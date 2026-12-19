import api from '@/services/api';

export const EMAIL_CATEGORIES = [
    'INTERVIEW_INVITATION',
    'REJECTION',
    'JOB_OFFER',
    'ASSESSMENT',
    'FOLLOW_UP_REQUEST',
    'APPLICATION_CONFIRMATION',
    'OTHER',
    'UNKNOWN',
] as const;

export type EmailCategory = (typeof EMAIL_CATEGORIES)[number];

export interface EmailConnection {
    id: number;
    provider: string;
    email_address: string | null;
    status: string;
    scope: string | null;
    token_expires_at: string | null;
    last_synced_at: string | null;
    last_error: string | null;
    disconnected_at: string | null;
}

export interface EmailMessage {
    id: number;
    application_id: number | null;
    gmail_message_id: string;
    thread_id: string | null;
    subject: string | null;
    sender_email: string | null;
    sender_name: string | null;
    snippet: string | null;
    received_at: string | null;
    category: EmailCategory;
    confidence: number;
    explanation: string | null;
    classification_source: string;
    user_corrected: boolean;
    user_category: EmailCategory | null;
    classified_at: string | null;
}

export interface EmailStatus {
    configured: boolean;
    connection: EmailConnection | null;
    sync: Record<string, unknown> | null;
}

export interface SyncResult {
    status: string;
    imported: number;
    skipped: number;
    error: string | null;
}

export interface FollowUpDraft {
    subject: string;
    body: string;
    missing_information: string[];
    draft_only: boolean;
}

export const emailService = {
    status: () => api.get<EmailStatus>('/email/status'),
    authorize: () => api.post<{ url: string }>('/email/oauth/authorize', {}),
    callback: (code: string, state: string) => api.post<{ connection: EmailConnection }>('/email/oauth/callback', { code, state }),
    disconnect: (id: number) => api.post<{ connection: EmailConnection }>(`/email/connections/${id}/disconnect`, {}),
    sync: (id: number) => api.post<SyncResult>(`/email/connections/${id}/sync`, {}),
    messages: (params: Record<string, string | number | boolean> = {}) => api.get<{ messages: EmailMessage[] }>('/email/messages', { params }),
    message: (id: number) => api.get<{ message: EmailMessage }>(`/email/messages/${id}`),
    correct: (id: number, category: EmailCategory) => api.patch<{ message: EmailMessage }>(`/email/messages/${id}/classification`, { category }),
    associate: (id: number, applicationId: number) => api.post<{ message: EmailMessage }>(`/email/messages/${id}/associate`, { application_id: applicationId }),
    followUp: (id: number) => api.post<{ draft: FollowUpDraft }>(`/email/messages/${id}/follow-up`, {}),
};
