import type { JobMatch } from '@/types/job';

/**
 * Read-only shape of a persisted, user-owned eligibility assessment.
 *
 * The stored `data` snapshot mirrors the deterministic match payload. The
 * record is never recomputed by the frontend: Jobs.vue only reads this shape
 * from GET /api/v1/jobs/{id}/eligibility.
 */
export interface EligibilityProvenance {
    user_id?: number;
    resume_id?: number;
    resume_analysis_id?: number;
    generated_by_provider?: string | null;
    generated_by_model?: string | null;
    is_mock?: boolean;
    analysis_mode?: string | null;
    evidence_policy?: string | null;
    unverified_handling?: string | null;
}

export interface EligibilityResumeSummary {
    id: number;
    user_id?: number;
    original_name?: string | null;
    mime_type?: string | null;
    size?: number | null;
    created_at?: string | null;
}

export interface EligibilityAnalysisSummary {
    id: number;
    status?: string | null;
    generated_by_provider?: string | null;
    generated_by_model?: string | null;
    is_mock?: boolean;
    created_at?: string | null;
}

export interface StoredEligibilityAssessment {
    id: number;
    user_id: number;
    job_listing_id: number;
    resume_id: number | null;
    resume_analysis_id: number | null;
    status: string;
    score: number;
    data?: JobMatch | null;
    provenance?: EligibilityProvenance | null;
    resume?: EligibilityResumeSummary | null;
    resume_analysis?: EligibilityAnalysisSummary | null;
    created_at?: string | null;
    updated_at?: string | null;
}

export interface StoredEligibilityResponse {
    eligibility_assessment: StoredEligibilityAssessment;
}
