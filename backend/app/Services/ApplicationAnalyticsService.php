<?php

namespace App\Services;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\User;
use App\Services\ApplicationReadinessService;
use Carbon\Carbon;
use Illuminate\Support\Collection;

/**
 * Deterministic application analytics from existing records only.
 * No paid AI, no fabricated outcomes. Rates are null when insufficient data.
 */
class ApplicationAnalyticsService
{
    public function __construct(private ApplicationReadinessService $readiness) {}

    /**
     * @return array<string,mixed>
     */
    public function summarize(User $user, ?string $from = null, ?string $to = null): array
    {
        $query = Application::where('user_id', $user->id);

        $fromDate = $from ? Carbon::parse($from)->startOfDay() : null;
        $toDate = $to ? Carbon::parse($to)->endOfDay() : null;

        if ($fromDate) {
            $query->where('created_at', '>=', $fromDate);
        }
        if ($toDate) {
            $query->where('created_at', '<=', $toDate);
        }

        $apps = $query->with(['jobListing', 'resume'])->get();

        $total = $apps->count();

        $byStatus = [];
        foreach (Application::STATUSES as $s) {
            $byStatus[$s] = 0;
        }
        foreach ($apps as $a) {
            if (isset($byStatus[$a->status])) {
                $byStatus[$a->status]++;
            }
        }

        // Applications over time (by created_at date)
        $overTime = $apps->groupBy(fn ($a) => $a->created_at?->toDateString() ?? 'unknown')
            ->map(fn (Collection $g) => $g->count())
            ->sortKeys()
            ->toArray();

        // Interviews: applications with interview_date set or status in interview/offer
        $interviewCount = $apps->filter(fn ($a) => $a->interview_date !== null
            || in_array($a->status, ['interview', 'offer'], true))->count();

        $offerCount = $byStatus['offer'] ?? 0;
        $rejectedCount = $byStatus['rejected'] ?? 0;
        // Response rate: applications that moved beyond draft/saved (i.e. applied or later, or have applied_date)
        $respondedCount = $apps->filter(fn ($a) => $a->applied_date !== null
            || ! in_array($a->status, ['draft', 'saved'], true))->count();

        $preparedCount = ApplicationPreparation::where('user_id', $user->id)
            ->whereIn('application_id', $apps->pluck('id'))
            ->count();

        // Readiness completion (best-effort, computed for applications with jobs)
        $readyCount = 0;
        foreach ($apps as $a) {
            try {
                $r = $this->readiness->assess($user, $a->jobListing, $a);
                if (($r['readiness_status'] ?? '') === 'ready') {
                    $readyCount++;
                }
            } catch (\Throwable $e) {
                // skip
            }
        }

        $rate = fn (int $numerator, int $denominator): ?float => $denominator > 0
            ? round(($numerator / $denominator) * 100, 1)
            : null;

        return [
            'date_range' => [
                'from' => $fromDate?->toDateString(),
                'to' => $toDate?->toDateString(),
            ],
            'total_applications' => $total,
            'by_status' => $byStatus,
            'applications_over_time' => $overTime,
            'interview_count' => $interviewCount,
            'offer_count' => $offerCount,
            'rejected_count' => $rejectedCount,
            'interview_rate' => $rate($interviewCount, $total),
            'offer_rate' => $rate($offerCount, $total),
            'rejection_rate' => $rate($rejectedCount, $total),
            'response_rate' => $rate($respondedCount, $total),
            'prepared_count' => $preparedCount,
            'preparation_rate' => $rate($preparedCount, $total),
            'ready_count' => $readyCount,
            'readiness_rate' => $rate($readyCount, $total),
            'definitions' => [
                'interview_rate' => 'Applications with an interview date or status interview/offer, divided by total applications in range.',
                'offer_rate' => 'Applications with status offer, divided by total applications in range.',
                'rejection_rate' => 'Applications with status rejected, divided by total applications in range.',
                'response_rate' => 'Applications that moved beyond draft/saved (applied or later, or have an applied date), divided by total applications in range.',
                'preparation_rate' => 'Applications with a preparation record, divided by total applications in range.',
                'readiness_rate' => 'Applications assessed as Ready, divided by total applications in range.',
            ],
            'insufficient_data' => $total === 0,
        ];
    }
}
