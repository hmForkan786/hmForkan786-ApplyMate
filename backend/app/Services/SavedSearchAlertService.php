<?php

namespace App\Services;

use App\Models\Notification;
use App\Models\SavedSearch;
use App\Models\User;
use Illuminate\Database\QueryException;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Facades\Log;
use Illuminate\Support\Facades\Schema;

/**
 * Generates in-app job alerts for active saved searches.
 *
 * - Only newly discovered matching jobs are alerted (jobs created after the
 *   per-search watermark / last alert run).
 * - Stable deduplication keys prevent repeated alerts for the same job+search.
 * - No paid AI calls, no email/push, no automatic application submission.
 */
class SavedSearchAlertService
{
    public function __construct(
        private JobSearchCriteriaService $criteriaService,
        private JobMatchingService $matcher,
    ) {}

    public function processAllDue(): int
    {
        // Defensive guard: schema may be pending/unavailable in some environments.
        // Skip safely (no alerts/notifications dispatched) instead of throwing.
        try {
            if (! Schema::hasTable('saved_searches')) {
                return 0;
            }

            $count = 0;

            SavedSearch::with('user')
                ->where('alerts_enabled', true)
                ->get()
                ->each(function (SavedSearch $search) use (&$count): void {
                    if ($this->isDue($search)) {
                        $count += $this->processSearch($search);
                    }
                });

            return $count;
        } catch (QueryException $e) {
            Log::warning('SavedSearch alerts skipped due to schema/query issue', ['error' => $e->getMessage()]);
            return 0;
        }
    }

    public function processSearch(SavedSearch $search): int
    {
        $user = $search->user;
        if (! $user) {
            return 0;
        }

        $criteria = is_array($search->criteria) ? $search->criteria : [];
        $now = now();

        // Watermark: only jobs created after the last alert run are considered
        // "newly discovered" (prevents flooding historical/old listings).
        $since = $search->last_alerted_at ?? $search->updated_at ?? $search->created_at ?? $now;

        $query = \App\Models\JobListing::with('source')->where('created_at', '>', $since);

        if (! empty($criteria['use_preferences'])) {
            $this->criteriaService->applyPreferenceFilters($user, $query);
        }
        $this->criteriaService->applyFilters($query, $criteria, false);

        $jobs = $query->latest('id')->limit(200)->get();

        $created = 0;
        $minScore = array_key_exists('min_match_score', $criteria) ? (int) $criteria['min_match_score'] : null;

        if ($minScore !== null) {
            $profile = $user->profile;
            $jobs = $jobs->filter(function ($job) use ($user, $profile, $minScore) {
                $match = $this->matcher->score($job, $user, $profile);
                return ($match['score'] ?? 0) >= $minScore;
            });
        }

        foreach ($jobs as $job) {
            $dedup = 'job_alert:'.$search->id.':'.$job->id;
            $created += $this->createNotification(
                $user,
                'job_alert',
                'New job matches: '.$search->name,
                sprintf('%s at %s matches your saved search.', $job->title, $job->company_name),
                $dedup,
                (int) $job->id
            );
        }

        $search->forceFill(['last_alerted_at' => $now])->save();

        return $created;
    }

    private function isDue(SavedSearch $search): bool
    {
        if (! $search->alerts_enabled) {
            return false;
        }

        $freq = max(1, (int) ($search->alert_frequency_minutes ?? 1440));
        if (! $search->last_alerted_at) {
            return true;
        }

        return $search->last_alerted_at->lte(now()->subMinutes($freq));
    }

    private function createNotification(
        User $user,
        string $type,
        string $title,
        string $message,
        string $dedupKey,
        ?int $jobListingId = null
    ): int {
        try {
            Notification::create([
                'user_id' => $user->id,
                'type' => $type,
                'title' => $title,
                'message' => $message,
                'application_id' => null,
                'job_listing_id' => $jobListingId,
                'dedup_key' => $dedupKey,
            ]);

            return 1;
        } catch (UniqueConstraintViolationException $e) {
            return 0;
        }
    }
}
