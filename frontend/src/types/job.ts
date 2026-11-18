export interface JobSource {
    id: number;
    name: string;
    type: string | null;
    base_url: string | null;
    last_success_at?: string | null;
    last_imported_at?: string | null;
    last_import_status?: string | null;
    health_status?: string | null;
}

export interface JobFreshness {
    posted_at?: string | null;
    last_seen_at?: string | null;
    source_last_success_at?: string | null;
    source_last_imported_at?: string | null;
}

export interface Job {
    id: number;
    job_source_id: number | null;
    source: JobSource | null;
    company_name: string;
    company_website: string | null;
    title: string;
    location: string | null;
    country: string | null;
    remote_type: 'remote' | 'on_site' | 'hybrid' | null;
    employment_type: string | null;
    salary_min: number | null;
    salary_max: number | null;
    salary_currency: string | null;
    salary_period: string | null;
    description: string;
    requirements: string | null;
    required_skills?: string[] | null;
    preferred_skills?: string[] | null;
    application_deadline: string | null;
    expires_at?: string | null;
    source_url: string | null;
    external_id: string | null;
    sponsorship_status: 'supported' | 'unavailable' | 'unknown';
    sponsorship_evidence?: string | null;
    data_quality: string | null;
    quality_issues?: string[] | null;
    posted_at: string | null;
    created_at: string;
    updated_at: string;
    lifecycle_status?: 'active' | 'expired' | 'past_deadline' | 'unknown_expiry' | string;
    lifecycle_label?: string;
    is_active_listing?: boolean;
    freshness?: JobFreshness;
}

export interface JobDetailResponse {
    job: Job;
    match?: JobMatch | null;
    apply_url?: string | null;
    apply_url_safe?: boolean;
}

export type ReadinessStatus = 'ready' | 'ready_with_warnings' | 'needs_preparation' | 'unknown_insufficient_evidence';

export interface ReadinessChecklistItem {
    id: string;
    label: string;
    status: string;
    source?: string;
    evidence?: string[];
    reason?: string;
    completed?: boolean;
    action_link?: string | null;
}

export interface ReadinessAssessment {
    readiness_status: ReadinessStatus | string;
    readiness_label: string;
    summary: string;
    completed_count: number;
    total_count: number;
    checklist: ReadinessChecklistItem[];
    eligibility_assessment?: EligibilityAssessmentItem[];
    match_score?: number;
    disclaimer?: string;
}

export interface ReadinessResponse {
    job_id?: number;
    application_id?: number | null;
    readiness: ReadinessAssessment;
}

export interface WorkflowStep {
    key: string;
    label: string;
    completed: boolean;
    optional?: boolean;
    status?: 'completed' | 'pending' | 'optional' | 'unknown' | string;
    action?: string | null;
    reason?: string | null;
}

export interface WorkflowSummary {
    job_id: number;
    application_id?: number | null;
    application_status: string;
    current_stage: string;
    completed_count: number;
    total_count: number;
    readiness_status: string;
    readiness_label: string;
    match_score?: number;
    eligibility?: string | null;
    steps: WorkflowStep[];
    pending_actions: WorkflowStep[];
    prepared_documents: {
        cover_letter: boolean;
        resume_export: boolean;
        interview_prep: boolean;
        follow_up: boolean;
    };
    manual_approval_required: boolean;
    disclaimer?: string;
}

export interface WorkflowResponse {
    workflow: WorkflowSummary;
}

export interface ApplicationAnalytics {
    date_range: { from: string | null; to: string | null };
    total_applications: number;
    by_status: Record<string, number>;
    applications_over_time: Record<string, number>;
    interview_count: number;
    offer_count: number;
    rejected_count: number;
    interview_rate: number | null;
    offer_rate: number | null;
    rejection_rate: number | null;
    response_rate: number | null;
    prepared_count: number;
    preparation_rate: number | null;
    ready_count: number;
    readiness_rate: number | null;
    definitions: Record<string, string>;
    insufficient_data: boolean;
}

export interface PaginatedJobs {
    data: Job[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from: number | null;
    to: number | null;
}

export type EligibilityStatus = 'met' | 'missing' | 'unknown' | 'potential_blocker';

export interface EligibilityAssessmentItem {
    category: string;
    label: string;
    status: EligibilityStatus | string;
    source?: 'confirmed' | 'inferred' | 'unknown' | string;
    evidence?: string[];
    notes?: string[];
}

export interface EligibilitySummary {
    status: 'confirmed_eligible' | 'potentially_eligible' | 'needs_verification' | 'likely_ineligible' | string;
    label: string;
    reason: string;
}

export interface JobMatch {
    score: number;
    matched_skills: string[];
    missing_skills: string[];
    explanation: string[];
    warnings: string[];
    sponsorship_status?: string;
    eligibility?: string;
    eligibility_assessment?: EligibilityAssessmentItem[];
    /** Additive explainability fields (deterministic, evidence-based). */
    eligibility_summary?: EligibilitySummary;
    match_quality_reasons?: string[];
    eligibility_concerns?: string[];
}

export interface RecommendedJobRow {
    job: Job;
    match: JobMatch;
}

export interface RecommendedJobsResponse {
    data: RecommendedJobRow[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from?: number | null;
    to?: number | null;
}
