<?php

namespace Tests\Feature\BrowserAutomation;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class BrowserTaskTest extends TestCase
{
    use RefreshDatabase;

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

    public function test_browser_tasks_require_auth(): void
    {
        $this->getJson('/api/v1/browser-tasks', self::SPA_HEADERS)->assertStatus(401);
        $this->postJson('/api/v1/browser-tasks', ['url' => 'https://example.com'], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_unsafe_url_rejected(): void
    {
        $this->registerAndLogin();

        $this->postJson('/api/v1/browser-tasks', ['url' => 'http://127.0.0.1/foo'], self::SPA_HEADERS)
            ->assertStatus(422);
    }

    public function test_task_dispatch_and_result(): void
    {
        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response([
                'status' => 'completed',
                'title' => 'Engineer',
                'company' => 'ACME',
                'location' => 'Remote',
                'description' => 'Build things.',
                'needs_user_action' => false,
                'error' => null,
                'url' => 'https://example.com/job',
            ], 200),
        ]);

        $this->registerAndLogin();

        $resp = $this->postJson('/api/v1/browser-tasks', ['url' => 'https://example.com/job'], self::SPA_HEADERS);
        $resp->assertStatus(202);
        $taskId = $resp->json('task.id');

        $task = \App\Models\BrowserTask::find($taskId);
        $this->assertSame('completed', $task->status);
        $this->assertSame('Engineer', $task->result['title']);
        $this->assertNotNull($task->duration_ms);
    }

    public function test_retry_failed_task(): void
    {
        $user = $this->registerAndLogin();

        $task = \App\Models\BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'failed',
            'retry_count' => 0,
        ]);

        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
        Http::fake([
            '127.0.0.1:8100/tasks' => Http::response(['status' => 'completed', 'title' => 'X'], 200),
        ]);

        $this->postJson("/api/v1/browser-tasks/{$task->id}/retry", [], self::SPA_HEADERS)
            ->assertStatus(202);

        $task->refresh();
        $this->assertSame('completed', $task->status);
    }

    public function test_retry_limit(): void
    {
        $user = $this->registerAndLogin();

        $task = \App\Models\BrowserTask::create([
            'user_id' => $user->id,
            'task_type' => 'extract_job',
            'url' => 'https://example.com/job',
            'status' => 'failed',
            'retry_count' => 3,
        ]);

        $this->postJson("/api/v1/browser-tasks/{$task->id}/retry", [], self::SPA_HEADERS)
            ->assertStatus(422);
    }

    public function test_health_endpoint(): void
    {
        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
        Http::fake([
            '127.0.0.1:8100/health/ready' => Http::response(['status' => 'ok', 'readiness' => 'ready', 'version' => '1.0.0'], 200),
        ]);

        $this->registerAndLogin();

        $resp = $this->getJson('/api/v1/browser-tasks/health', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertSame('online', $resp->json('worker'));
    }
}
