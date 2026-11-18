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
    follow_up_date: string | null;
    interview_date: string | null;
    reminder_at: string | null;
    interview_notes: string | null;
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

/** Execution assistant (guided, manual-only; never auto-submits). */
export type ExecutionStatus = 'prepared' | 'awaiting_user_action' | 'submitted_confirmed' | 'failed' | 'unknown';

export interface ExecutionFieldMappingItem {
    proposed_value: string | null;
    source?: string;
    confidence?: string;
    editable?: boolean;
    note?: string | null;
}

export interface ExecutionAuditEvent {
    event: string;
    at: string;
    actor_id?: number | null;
    actor?: string | null;
    actor_type?: string | null;
    details?: Record<string, any>;
}

export interface ExecutionEvidenceRecord {
    type?: string | null;
    description?: string | null;
    confirmed_at?: string | null;
    confirmed_by_user_id?: number | null;
    confirmed_by?: string | null;
    verification?: string | null; // user_reported_unverified
}

export interface ExecutionState {
    application_id?: number | null;
    job_id?: number | null;
    apply_url?: string | null;
    execution_status: ExecutionStatus;
    supported_steps?: string[];
    manual_actions_required?: string[];
    errors?: string[];
    warnings?: string[];
    field_mapping?: Record<string, ExecutionFieldMappingItem | string | null>;
    reviewed?: boolean;
    reviewed_at?: string | null;
    explicit_user_confirmation?: boolean;
    confirmation_evidence?: string | null;
    confirmed_at?: string | null;
    form_analysis?: {
        supported?: boolean;
        blockers?: string[];
        fields?: Array<Record<string, any>>;
        manual_steps?: string[];
    } | null;
    evidence_record?: ExecutionEvidenceRecord | null;
    audit_history?: ExecutionAuditEvent[];
    timestamps?: Record<string, string | null | undefined>;
    disclaimer?: string;
    task_status?: string;
    manual_notes?: string | null;
}

export interface ExecutionResponse {
    execution: ExecutionState;
    task?: { id: number; status: string; task_type: string; url: string; error?: string | null; error_category?: string | null; finished_at?: string | null } | null;
}
