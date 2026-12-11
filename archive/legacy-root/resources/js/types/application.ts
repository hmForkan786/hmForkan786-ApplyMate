export type ApplicationStatus =
    | 'draft'
    | 'saved'
    | 'ready'
    | 'applied'
    | 'assessment'
    | 'interview'
    | 'offer'
    | 'rejected'
    | 'withdrawn';

export interface ApplicationStatusHistory {
    id: number;
    application_id: number;
    from_status: ApplicationStatus | null;
    to_status: ApplicationStatus;
    notes: string | null;
    created_at: string;
}

export interface Application {
    id: number;
    user_id: number;
    job_listing_id: number;
    resume_id: number | null;
    status: ApplicationStatus;
    applied_date: string | null;
    interview_date: string | null;
    cover_letter: string | null;
    notes: string | null;
    source: string | null;
    external_application_url: string | null;
    created_at: string;
    updated_at: string;
    job_listing?: import('./job').Job;
    resume?: import('./profile').Resume;
    status_histories?: ApplicationStatusHistory[];
}
