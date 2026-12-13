<?php

namespace App\Services;

use App\Models\EligibilityAssessment;
use App\Models\JobListing;
use App\Models\Resume;
use App\Models\ResumeAnalysis;
use App\Models\User;

class EligibilityAssessmentService
{
    public function __construct(private JobMatchingService $matcher) {}

    /**
     * Persist an explainable assessment linked to the user, job, resume and the
     * exact analysis snapshot used. Suggestions are deliberately excluded.
     *
     * @throws \RuntimeException when the selected resume has no completed analysis.
     */
    public function assessAndStore(User $user, JobListing $job, Resume $resume): EligibilityAssessment
    {
        if ($resume->user_id !== $user->id) {
            abort(403, 'Forbidden.');
        }

        $analysis = ResumeAnalysis::where('user_id', $user->id)
            ->where('resume_id', $resume->id)
            ->where('status', 'completed')
            ->latest()
            ->first();

        if ($analysis === null) {
            throw new \RuntimeException('Analyze this resume before requesting eligibility evidence.');
        }

        $user->loadMissing(['profile', 'educations', 'experiences', 'resumes']);

        // The explicit analysis belongs to this resume; no other user's or
        // other resume's extracted data can influence the assessment.
        $match = $this->matcher->score($job, $user, $user->profile, $analysis);

        return EligibilityAssessment::create([
            'user_id' => $user->id,
            'job_listing_id' => $job->id,
            'resume_id' => $resume->id,
            'resume_analysis_id' => $analysis->id,
            'status' => (string) ($match['eligibility_summary']['status'] ?? 'unknown'),
            'score' => (int) ($match['score'] ?? 0),
            'data' => $match,
            'provenance' => [
                'user_id' => $user->id,
                'resume_id' => $resume->id,
                'resume_analysis_id' => $analysis->id,
                'generated_by_provider' => $analysis->generated_by_provider,
                'generated_by_model' => $analysis->generated_by_model,
                'is_mock' => (bool) $analysis->is_mock,
                'analysis_mode' => $analysis->extracted['analysis_mode'] ?? 'unknown',
                'evidence_policy' => 'Profile fields and resume-analysis extracted fields only; AI suggestions are excluded.',
                'unverified_handling' => 'Requirements not evidenced are reported as missing or unknown, never confirmed.',
            ],
        ]);
    }
}
