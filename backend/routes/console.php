<?php

use App\Models\JobSource;
use Illuminate\Foundation\Inspiring;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Log;
use Illuminate\Support\Facades\Schedule;
use Illuminate\Support\Facades\Schema;

Artisan::command('inspire', function () {
    $this->comment(Inspiring::quote());
})->purpose('Display an inspiring quote');

// Dispatch due scheduled imports every minute.
Schedule::call(function () {
    $due = JobSource::where('enabled', true)
        ->where('schedule_enabled', true)
        ->where(function ($q) {
            $q->whereNull('next_run_at')->orWhere('next_run_at', '<=', now());
        })
        ->get();

    foreach ($due as $source) {
        \App\Jobs\RunJobSourceImport::dispatch($source->id);
        $source->update([
            'next_run_at' => now()->addMinutes($source->schedule_interval_minutes ?: 60),
        ]);
    }
})->everyMinute()->name('job-sources:scheduled')->withoutOverlapping();

// Scheduled user-data backups are opt-in. The scheduler never starts a daemon.
Schedule::command('applymate:backup:run')
    ->daily()
    ->name('backups:daily')
    ->when(fn () => (bool) config('backup.schedule.enabled', false))
    ->withoutOverlapping();

// Generate in-app reminders daily.
Schedule::call(function () {
    app(\App\Services\NotificationService::class)->generateAll();
})->daily()->name('notifications:generate')->withoutOverlapping();

// Process saved-search job alerts (configurable per-search frequency, in-app only).
// Guarded: if the saved_searches schema is not present (e.g. pending migration in
// this environment), skip safely without dispatching alerts or crashing the scheduler.
Schedule::call(function () {
    try {
        if (! Schema::hasTable('saved_searches')) {
            return;
        }
        app(\App\Services\SavedSearchAlertService::class)->processAllDue();
    } catch (\Illuminate\Database\QueryException $e) {
        Log::warning('saved-searches:alerts skipped due to schema/query issue', ['error' => $e->getMessage()]);
    }
})->everyFifteenMinutes()->name('saved-searches:alerts')->withoutOverlapping();
