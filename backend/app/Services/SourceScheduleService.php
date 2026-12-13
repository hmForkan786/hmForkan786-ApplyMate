<?php

namespace App\Services;

use App\Models\JobSource;

/** Per-source scheduling with a safe minimum interval floor. */
class SourceScheduleService
{
    public function configure(JobSource $source, string $interval): JobSource
    {
        $floor = max(60, (int) config('sources.sync_min_interval_minutes', 360));
        $minutes = match ($interval) {
            'MANUAL' => 0,
            'DAILY' => 1440,
            'WEEKLY' => 10080,
            default => max($floor, (int) $interval),
        };
        $source->update([
            'schedule_enabled' => $minutes > 0,
            'schedule_interval_minutes' => $minutes > 0 ? $minutes : null,
            'next_scheduled_sync_at' => $minutes > 0 ? now()->addMinutes($minutes) : null,
        ]);

        return $source->fresh();
    }

    public function pause(JobSource $source): JobSource
    {
        $source->update(['schedule_enabled' => false]);

        return $source->fresh();
    }

    public function disable(JobSource $source): JobSource
    {
        $source->update(['schedule_enabled' => false, 'lifecycle_status' => 'DISABLED']);

        return $source->fresh();
    }

    /** @return list<JobSource> */
    public function due(): array
    {
        return JobSource::where('schedule_enabled', true)
            ->where('lifecycle_status', 'CONNECTED')
            ->where(function ($q) {
                $q->whereNull('next_scheduled_sync_at')->orWhere('next_scheduled_sync_at', '<=', now());
            })->get()->all();
    }
}
