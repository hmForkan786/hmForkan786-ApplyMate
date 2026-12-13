<?php

namespace App\Jobs;

use App\Models\BrowserTask;
use Illuminate\Bus\Queueable;
use Illuminate\Contracts\Queue\ShouldBeUnique;
use Illuminate\Contracts\Queue\ShouldQueue;
use Illuminate\Foundation\Bus\Dispatchable;
use Illuminate\Queue\InteractsWithQueue;
use Illuminate\Queue\SerializesModels;
use Illuminate\Support\Facades\Http;

class RunBrowserTask implements ShouldQueue, ShouldBeUnique
{
    use Dispatchable, InteractsWithQueue, Queueable, SerializesModels;

    public int $tries = 3;
    public int $timeout = 60;
    public array $backoff = [15, 30, 60];

    /**
     * Prevent duplicate active queue jobs for the same browser task.
     * The lock is held for the duration of job processing (including retries)
     * and released when the job completes or fails permanently.
     */
    public int $uniqueFor = 300;

    public function __construct(public int $taskId) {}

    public function uniqueId(): string
    {
        return 'browser-task-' . $this->taskId;
    }

    public function handle(): void
    {
        $task = BrowserTask::find($this->taskId);
        if (! $task) {
            return;
        }

        // Never re-execute completed or needs_user_action tasks.
        if (in_array($task->status, ['completed', 'needs_user_action'], true)) {
            return;
        }

        // Combined retry limit: prevent unlimited cycles between
        // automatic queue retries and manual retries.
        if (($task->retry_count ?? 0) >= 3) {
            $task->update([
                'status' => 'failed',
                'error' => 'Retry limit reached.',
                'error_category' => 'retry_limit',
                'finished_at' => now(),
            ]);
            return;
        }

        // Atomic check-and-set: only transition from queued or failed to running.
        // This prevents two queue consumers from starting the same task simultaneously.
        // The WHERE clause ensures only one consumer wins the race.
        $updated = BrowserTask::where('id', $this->taskId)
            ->whereIn('status', ['queued', 'failed'])
            ->update(['status' => 'running', 'started_at' => now()]);

        if ($updated === 0) {
            // Task not eligible (already running, completed, or needs_user_action).
            return;
        }

        // Re-fetch to get the updated state.
        $task = BrowserTask::find($this->taskId);
        $task->increment('retry_count');

        $workerUrl = rtrim((string) config('services.browser_worker.url', ''), '/');
        $token = (string) config('services.browser_worker.token', '');

        if ($workerUrl === '' || $token === '') {
            $task->update([
                'status' => 'failed',
                'error' => 'Worker is not configured.',
                'error_category' => 'unconfigured',
                'finished_at' => now(),
            ]);
            return;
        }

        $start = microtime(true);
        $category = null;

        try {
            // Execution assistant tasks request read-only form analysis from worker.
            $workerTaskType = $task->task_type === 'execution_assist' ? 'analyze_apply_form' : $task->task_type;

            $response = Http::timeout(45)
                ->withHeaders(['X-Worker-Token' => $token])
                ->post("{$workerUrl}/tasks", [
                    'url' => $task->url,
                    'task_type' => $workerTaskType,
                ]);

            $durationMs = (int) round((microtime(true) - $start) * 1000);

            if ($response->successful()) {
                $data = $response->json() ?? [];
                $status = $data['status'] ?? 'completed';

                // Preserve execution assistant state stored in task.result.
                $resultPayload = $data;
                if ($task->task_type === 'execution_assist') {
                    $existing = is_array($task->result) ? $task->result : [];
                    $execution = is_array($existing['execution'] ?? null) ? $existing['execution'] : [];
                    $analysis = $data['analysis'] ?? null;
                    if (is_array($analysis)) {
                        $execution['form_analysis'] = [
                            'supported' => (bool) ($analysis['supported'] ?? false),
                            'blockers' => array_values(array_filter($analysis['blockers'] ?? [], 'is_string')),
                            'fields' => is_array($analysis['fields'] ?? null) ? $analysis['fields'] : [],
                            'manual_steps' => is_array($analysis['manual_steps'] ?? null) ? $analysis['manual_steps'] : [],
                        ];
                        $blockers = $execution['form_analysis']['blockers'];
                        if (! empty($blockers) && ($execution['execution_status'] ?? '') !== 'submitted_confirmed') {
                            $execution['execution_status'] = 'awaiting_user_action';
                            $execution['manual_actions_required'] = array_values(array_unique(array_merge(
                                $execution['manual_actions_required'] ?? [],
                                ['Manual action required due to: ' . implode(', ', $blockers)]
                            )));
                        } elseif (($execution['form_analysis']['supported'] ?? false) === true
                            && in_array($execution['execution_status'] ?? '', ['unknown', 'prepared'], true)) {
                            $execution['execution_status'] = 'awaiting_user_action';
                        }
                    }
                    $execution['timestamps']['analysis_finished_at'] = now()->toIso8601String();
                    $existing['execution'] = $execution;
                    $existing['analysis'] = $analysis;
                    $existing['worker'] = $data;
                    $resultPayload = $existing;
                }

                $task->update([
                    'status' => $status,
                    'result' => $resultPayload,
                    'error' => $data['error'] ?? null,
                    'error_category' => $status === 'failed' ? 'worker_error' : null,
                    'worker_status' => $response->status(),
                    'duration_ms' => $durationMs,
                    'finished_at' => now(),
                ]);
            } else {
                $task->update([
                    'status' => 'failed',
                    'error' => 'Worker returned ' . $response->status(),
                    'error_category' => 'http_error',
                    'worker_status' => $response->status(),
                    'duration_ms' => $durationMs,
                    'finished_at' => now(),
                ]);
                $this->fail('Worker HTTP error');
            }
        } catch (\Illuminate\Http\Client\ConnectionException $e) {
            $durationMs = (int) round((microtime(true) - $start) * 1000);
            $task->update([
                'status' => 'failed',
                'error' => 'Worker unreachable.',
                'error_category' => 'connection',
                'duration_ms' => $durationMs,
                'finished_at' => now(),
            ]);
            throw $e;
        } catch (\Throwable $e) {
            $durationMs = (int) round((microtime(true) - $start) * 1000);
            $task->update([
                'status' => 'failed',
                'error' => 'Unexpected error.',
                'error_category' => 'unexpected',
                'duration_ms' => $durationMs,
                'finished_at' => now(),
            ]);
            throw $e;
        }
    }

    public function failed(\Throwable $e): void
    {
        $task = BrowserTask::find($this->taskId);
        if ($task && ! in_array($task->status, ['completed', 'needs_user_action'], true)) {
            $task->update([
                'status' => 'failed',
                'error' => 'Task failed after retries.',
                'error_category' => 'retry_exhausted',
                'finished_at' => now(),
            ]);
        }
    }
}
