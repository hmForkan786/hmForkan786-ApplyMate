<?php

namespace App\Jobs;

use App\Models\JobSource;
use App\Services\JobImport\JobImportService;
use Illuminate\Bus\Queueable;
use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Bus\Dispatchable;
use Illuminate\Queue\InteractsWithQueue;
use Illuminate\Queue\SerializesModels;

class RunJobSourceImport implements ShouldQueue
{
    use Dispatchable, InteractsWithQueue, Queueable, SerializesModels;

    public int $tries = 3;
    public int $timeout = 120;
    public array $backoff = [30, 60, 120];

    public function __construct(public int $jobSourceId) {}

    public function handle(JobImportService $service): void
    {
        $source = JobSource::find($this->jobSourceId);
        if (! $source || ! $source->enabled) {
            return;
        }

        $service->import($source);
    }
}
