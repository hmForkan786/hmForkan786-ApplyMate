<?php

namespace App\Services;

use App\Models\JobListing;
use App\Models\JobProfileAssessment;
use App\Models\User;

/** Persists deterministic profile/job assessments with provenance. */
class JobProfileAssessmentService
{
    public function __construct(private JobMatchingService $matcher) {}

    /** @param array<string, mixed> $analysis @return array<string, mixed> */
    public function assess(User $user, JobListing $job, array $analysis = []): array
    {
        $result = $this->matcher->scoreWithBreakdown($job, $user, $user->profile, $analysis);
        $record = JobProfileAssessment::create([
            'user_id' => $user->id,
            'job_listing_id' => $job->id,
            'score' => $result['score'],
            'recommendation' => $result['recommendation'],
            'breakdown' => $result['breakdown'],
            'matched' => $result['matched'],
            'missing' => $result['missing'],
            'provenance' => [
                'profile_id' => $user->profile?->id,
                'analysis_provider' => $analysis['provider'] ?? null,
                'generated_at' => now()->toIso8601String(),
            ],
        ]);

        return array_merge($result, ['assessment_id' => $record->id]);
    }

    public function latest(User $user, JobListing $job): ?JobProfileAssessment
    {
        return JobProfileAssessment::where('user_id', $user->id)
            ->where('job_listing_id', $job->id)
            ->latest()->first();
    }
}
