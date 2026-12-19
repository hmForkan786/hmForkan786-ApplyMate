import api from './api';
import type { StoredEligibilityAssessment, StoredEligibilityResponse } from '@/types/eligibility';

/**
 * Read persisted eligibility evidence for a job.
 *
 * This function is deliberately GET-only. The Jobs evidence review panel uses
 * it to display an existing assessment and must never create or recompute one.
 */
export async function getLatestEligibilityEvidence(jobId: number): Promise<StoredEligibilityAssessment> {
    const { data } = await api.get<StoredEligibilityResponse>(`/jobs/${jobId}/eligibility`);
    return data.eligibility_assessment;
}

/**
 * Explicitly create stored eligibility evidence for a job from one of the
 * current user's resumes. The backend rejects a resume without a completed
 * analysis (422) and rejects another user's resume (403).
 *
 * This function is called only by the separate "Create stored evidence" UI
 * action. Opening the read-only evidence panel never calls it.
 */
export async function createEligibilityEvidence(
    jobId: number,
    resumeId: number,
): Promise<StoredEligibilityAssessment> {
    const { data } = await api.post<StoredEligibilityResponse>(`/jobs/${jobId}/eligibility`, {
        resume_id: resumeId,
    });
    return data.eligibility_assessment;
}
