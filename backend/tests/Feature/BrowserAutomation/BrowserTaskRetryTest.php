<?php

namespace Tests\Feature\BrowserAutomation;

use App\Jobs\RunBrowserTask;
use App\Models\BrowserTask;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class BrowserTaskRetryTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
    }

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function registerAndLogin(): \App\Models\User
    {
        $user = \App\Models\User::factory()->create();
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
        return $user;
    }

    /**
     * Scenario A: ConnectionException → retry → success.
     */
    public function test_scenario_a_connection_exception_then_success(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'queued',
            'retry_count' => 0,
            'queued_at' => now(),
        ]);

        // First attempt: ConnectionException
        $callCount = 0;
        Http::fake([
            '127.0.0.1:8100/tasks' => function () use (&$callCount) {
                $callCount++;
                if ($callCount === 1) {
                    throw new ConnectionException('Connection refused');
                }
                return Http::response([
                    'status' => 'completed',
                    'title' => 'Engineer',
                    'company' => 'ACME',
                    'location' => 'Remote',
                    'description' => 'Build things.',
                ], 200);
            },
        ]);

        $job1 = new RunBrowserTask($task->id);

        try {
            $job1->handle();
        } catch (ConnectionException $e) {
            // Expected: exception propagated for Laravel retry
        }

        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame('connection', $task->error_category);
        $this->assertSame(1, $task->retry_count);

        // Second attempt (retry): success
        $job2 = new RunBrowserTask($task->id);
        $job2->handle();

        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame('Engineer', $task->result['title']);
        $this->assertSame(2, $task->retry_count);
        $this->assertNotNull($task->finished_at);
        $this->assertNotNull($task->duration_ms);
        $this->assertNull($task->error);
    }

    /**
     * Scenario B: All attempts fail with ConnectionException.
     */
    public function test_scenario_b_all_connection_exceptions(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'queued',
            'retry_count' => 0,
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => function () {
                throw new ConnectionException('Connection refused');
            },
        ]);

        // Attempt 1
        $job1 = new RunBrowserTask($task->id);
        try { $job1->handle(); } catch (ConnectionException $e) { /* expected */ }
        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame(1, $task->retry_count);

        // Attempt 2
        $job2 = new RunBrowserTask($task->id);
        try { $job2->handle(); } catch (ConnectionException $e) { /* expected */ }
        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame(2, $task->retry_count);

        // Attempt 3
        $job3 = new RunBrowserTask($task->id);
        try { $job3->handle(); } catch (ConnectionException $e) { /* expected */ }
        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame(3, $task->retry_count);

        // Attempt 4: blocked by retry limit
        $job4 = new RunBrowserTask($task->id);
        $job4->handle();
        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame(3, $task->retry_count);

        // Simulate failed() callback (retry exhaustion)
        $job4->failed(new ConnectionException('Connection refused'));
        $task->refresh();
        $this->assertSame('failed', $task->status);
        $this->assertSame('retry_exhausted', $task->error_category);
    }

    /**
     * Scenario C: Duplicate execution protection.
     */
    public function test_scenario_c_duplicate_execution_protection(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'queued',
            'retry_count' => 0,
            'queued_at' => now(),
        ]);

        $callCount = 0;
        Http::fake([
            '127.0.0.1:8100/tasks' => function () use (&$callCount) {
                $callCount++;
                return Http::response(['status' => 'completed', 'title' => 'Engineer'], 200);
            },
        ]);

        $job1 = new RunBrowserTask($task->id);
        $job1->handle();
        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame(1, $callCount);

        // Second job should skip
        $job2 = new RunBrowserTask($task->id);
        $job2->handle();
        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame(1, $callCount);
    }

    /**
     * Scenario C (variant): Atomic protection when status is 'running'.
     */
    public function test_scenario_c_atomic_running_protection(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'running',
            'retry_count' => 0,
            'started_at' => now(),
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'title' => 'Should Not Execute'], 200),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->handle();

        $task->refresh();
        $this->assertSame('running', $task->status);
    }

    /**
     * Scenario D: Manual retry limit enforcement.
     */
    public function test_scenario_d_manual_retry_limit_enforcement(): void
    {
        $user = $this->registerAndLogin();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'failed',
            'retry_count' => 3,
            'queued_at' => now(),
        ]);

        $this->postJson("/api/v1/browser-tasks/{$task->id}/retry", [], self::SPA_HEADERS)
            ->assertStatus(422);

        $task->refresh();
        $this->assertSame(3, $task->retry_count);
    }

    /**
     * Scenario D: Completed task cannot be manually retried.
     */
    public function test_scenario_d_completed_task_cannot_be_retried(): void
    {
        $user = $this->registerAndLogin();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'completed',
            'retry_count' => 1,
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'title' => 'X'], 200),
        ]);

        $this->postJson("/api/v1/browser-tasks/{$task->id}/retry", [], self::SPA_HEADERS)
            ->assertStatus(422);

        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame(1, $task->retry_count);
    }

    /**
     * Scenario D: needs_user_action task cannot be re-executed.
     */
    public function test_scenario_d_needs_user_action_not_retried(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'needs_user_action',
            'retry_count' => 0,
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'title' => 'Should Not Execute'], 200),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->handle();

        $task->refresh();
        $this->assertSame('needs_user_action', $task->status);
    }

    /**
     * ShouldBeUnique interface verification.
     */
    public function test_should_be_unique_interface(): void
    {
        $job1 = new RunBrowserTask(42);
        $job2 = new RunBrowserTask(42);
        $job3 = new RunBrowserTask(99);

        $this->assertInstanceOf(\Illuminate\Contracts\Queue\ShouldBeUnique::class, $job1);
        $this->assertSame($job1->uniqueId(), $job2->uniqueId());
        $this->assertNotSame($job1->uniqueId(), $job3->uniqueId());
        $this->assertSame(300, $job1->uniqueFor);
    }

    /**
     * Verify retry_count increments exactly once per execution attempt.
     */
    public function test_retry_count_increments_once_per_attempt(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'queued',
            'retry_count' => 0,
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'title' => 'X'], 200),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->handle();

        $task->refresh();
        $this->assertSame(1, $task->retry_count);

        // Second execution attempt (simulating retry) should skip (status=completed)
        $job2 = new RunBrowserTask($task->id);
        $job2->handle();

        $task->refresh();
        $this->assertSame(1, $task->retry_count); // Not incremented (skipped)
        $this->assertSame('completed', $task->status);
    }

    /**
     * Verify failed() callback does not overwrite completed task.
     */
    public function test_failed_callback_preserves_completed(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'completed',
            'result' => ['title' => 'Original'],
            'retry_count' => 1,
            'queued_at' => now(),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->failed(new \RuntimeException('Test error'));

        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame('Original', $task->result['title']);
    }

    /**
     * Verify failed() callback does not overwrite needs_user_action task.
     */
    public function test_failed_callback_preserves_needs_user_action(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'needs_user_action',
            'retry_count' => 1,
            'queued_at' => now(),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->failed(new \RuntimeException('Test error'));

        $task->refresh();
        $this->assertSame('needs_user_action', $task->status);
    }

    /**
     * Verify stale recovery allows retry.
     */
    public function test_stale_recovery_allows_retry(): void
    {
        $user = \App\Models\User::factory()->create();

        $task = BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'failed',
            'error' => 'Timed out (stale).',
            'error_category' => 'stale',
            'retry_count' => 1,
            'queued_at' => now(),
        ]);

        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'title' => 'Recovered',
            ], 200),
        ]);

        $job = new RunBrowserTask($task->id);
        $job->handle();

        $task->refresh();
        $this->assertSame('completed', $task->status);
        $this->assertSame('Recovered', $task->result['title']);
        $this->assertSame(2, $task->retry_count);
    }
}
