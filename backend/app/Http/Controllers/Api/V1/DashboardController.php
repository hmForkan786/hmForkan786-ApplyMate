<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\JobListing;
use App\Models\Profile;
use App\Services\JobMatchingService;
use App\Services\SystemSettingsService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class DashboardController extends Controller
{
    public function __construct(private JobMatchingService $matcher) {}

    public function index(Request $request): JsonResponse
    {
        $user = $request->user()->load(['profile', 'educations', 'experiences', 'resumes', 'applications.jobListing']);

        $apps = $user->applications;

        $byStatus = [];
        foreach (Application::STATUSES as $s) {
            $byStatus[$s] = 0;
        }
        foreach ($apps as $a) {
            if (isset($byStatus[$a->status])) {
                $byStatus[$a->status]++;
            }
        }

        $upcomingInterviews = $apps
            ->filter(fn ($a) => $a->interview_date && $a->interview_date->isFuture())
            ->sortBy('interview_date')
            ->take(5)
            ->values();

        $today = now()->startOfDay();
        $weekEnd = now()->addDays(7)->endOfDay();
        $upcomingFollowups = $apps
            ->filter(fn ($a) => $a->follow_up_date && $a->follow_up_date->between($today, $weekEnd))
            ->sortBy('follow_up_date')
            ->take(5)
            ->values();

        $overdueFollowups = $apps
            ->filter(fn ($a) => $a->follow_up_date && $a->follow_up_date->lt($today))
            ->sortBy('follow_up_date')
            ->take(5)
            ->values();

        $recentActivity = $apps->sortByDesc('updated_at')->take(5)->values();

        // Recommended count (jobs at or above the administrator-set minimum, excluding applied)
        $minScore = SystemSettingsService::recommendedMinScore();
        $appliedIds = $apps->pluck('job_listing_id')->all();
        $recommendedCount = JobListing::whereNotIn('id', $appliedIds ?: [0])
            ->get()
            ->filter(fn ($job) => $this->matcher->score($job, $user, $user->profile)['score'] >= $minScore)
            ->count();

        // Profile completion
        $profile = $user->profile;
        $score = 0;
        $total = 10;
        if ($user->name) $score++;
        if ($user->email) $score++;
        if ($profile?->phone) $score++;
        if ($profile?->location) $score++;
        if ($profile?->country) $score++;
        if ($profile?->summary) $score++;
        if (! empty($profile?->skills)) $score++;
        if ($user->educations->isNotEmpty()) $score++;
        if ($user->experiences->isNotEmpty()) $score++;
        if ($user->resumes->isNotEmpty()) $score++;
        $profileCompletion = (int) round(($score / $total) * 100);

        return response()->json([
            'total_applications' => $apps->count(),
            'by_status' => $byStatus,
            'upcoming_interviews' => $upcomingInterviews,
            'upcoming_followups' => $upcomingFollowups,
            'overdue_followups' => $overdueFollowups,
            'recent_activity' => $recentActivity,
            'recommended_count' => $recommendedCount,
            'recommended_min_score' => $minScore,
            'profile_completion' => $profileCompletion,
        ]);
    }
}
