<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Jobs\RunBrowserTask;
use App\Models\BrowserTask;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use App\Services\JobImport\UrlSafety;

class BrowserTaskController extends Controller
{
    public function health(Request $request): JsonResponse
    {
        $workerUrl = rtrim((string) config('services.browser_worker.url', ''), '/');
        $token = (string) config('services.browser_worker.token', '');

        if ($workerUrl === '' || $token === '') {
            return response()->json(['worker' => 'offline', 'error' => 'unconfigured'], 200);
        }

        try {
            $response = \Illuminate\Support\Facades\Http::timeout(5)
                ->withHeaders(['X-Worker-Token' => $token])
                ->get("{$workerUrl}/health/ready");

            $payload = $response->json() ?? [];
            $ready = $response->successful()
                && ($payload['status'] ?? null) === 'ok'
                && ($payload['readiness'] ?? null) === 'ready';

            return response()->json([
                'worker' => $ready ? 'online' : 'offline',
                'status' => $response->status(),
                'version' => $payload['version'] ?? null,
                'uptime_seconds' => $payload['uptime_seconds'] ?? null,
            ]);
        } catch (\Throwable $e) {
            return response()->json(['worker' => 'offline', 'error' => 'unreachable'], 200);
        }
    }

    public function index(Request $request): JsonResponse
    {
        // Recover stale running tasks.
        BrowserTask::where('user_id', $request->user()->id)
            ->where('status', 'running')
            ->where('started_at', '<', now()->subMinutes(5))
            ->update(['status' => 'failed', 'error' => 'Timed out (stale).', 'error_category' => 'stale', 'finished_at' => now()]);

        $tasks = BrowserTask::where('user_id', $request->user()->id)
            ->latest()
            ->limit(50)
            ->get();

        return response()->json(['tasks' => $tasks]);
    }

    public function retry(Request $request, BrowserTask $task): JsonResponse
    {
        if ($task->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        // Completed tasks must not be retried.
        if ($task->status === 'completed') {
            return response()->json(['message' => 'Completed tasks cannot be retried.'], 422);
        }

        // needs_user_action tasks must not be re-executed.
        if ($task->status === 'needs_user_action') {
            return response()->json(['message' => 'Tasks requiring user action cannot be retried.'], 422);
        }

        // Use a database transaction with row locking to prevent concurrent
        // retry requests from creating duplicate queue jobs.
        $result = \Illuminate\Support\Facades\DB::transaction(function () use ($task) {
            $lockedTask = BrowserTask::lockForUpdate()->find($task->id);

            if ($lockedTask->retry_count >= 3) {
                return response()->json(['message' => 'Retry limit reached.'], 422);
            }

            $lockedTask->update([
                'status' => 'queued',
                'error' => null,
                'error_category' => null,
                'retry_count' => $lockedTask->retry_count + 1,
                'queued_at' => now(),
                'started_at' => null,
                'finished_at' => null,
            ]);

            return $lockedTask->fresh();
        });

        if ($result instanceof JsonResponse) {
            return $result;
        }

        // ShouldBeUnique on RunBrowserTask prevents duplicate active queue jobs
        // for the same task ID via cache lock.
        RunBrowserTask::dispatch($result->id);

        return response()->json(['task' => $result], 202);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $request->validate([
            'url' => ['required', 'url', 'max:2048'],
            'task_type' => ['nullable', 'string', 'max:40'],
        ]);

        if (! UrlSafety::isSafe($data['url'])) {
            return response()->json(['message' => 'Unsafe or invalid URL.'], 422);
        }

        // Prevent duplicate active tasks for same URL (with row locking to
        // protect against concurrent requests creating duplicate tasks).
        $active = BrowserTask::where('user_id', $request->user()->id)
            ->where('url', $data['url'])
            ->whereIn('status', ['queued', 'running'])
            ->lockForUpdate()
            ->exists();
        if ($active) {
            return response()->json(['message' => 'A task for this URL is already running.'], 409);
        }

        $task = BrowserTask::create([
            'user_id' => $request->user()->id,
            'task_type' => $data['task_type'] ?? 'extract_job',
            'url' => $data['url'],
            'status' => 'queued',
            'queued_at' => now(),
        ]);

        // ShouldBeUnique on RunBrowserTask prevents duplicate active queue jobs
        // for the same task ID via cache lock.
        RunBrowserTask::dispatch($task->id);

        return response()->json(['task' => $task], 202);
    }
}
