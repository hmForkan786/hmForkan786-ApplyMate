<?php

namespace Tests\Feature\Api\V1;

use App\Support\RuntimeActivity;
use Tests\TestCase;

class RuntimeActivityGenerationTest extends TestCase
{
    private string $statePath;

    protected function setUp(): void
    {
        parent::setUp();
        $directory = storage_path('framework/testing');
        if (! is_dir($directory)) {
            mkdir($directory, 0775, true);
        }
        $this->statePath = $directory
            .DIRECTORY_SEPARATOR
            .'runtime-activity-'.bin2hex(random_bytes(8)).'.json';
        config([
            'runtime.activity_path' => $this->statePath,
            'runtime.start_generation' => 'generation-a',
        ]);
        @unlink($this->statePath);
    }

    protected function tearDown(): void
    {
        @unlink($this->statePath);
        parent::tearDown();
    }

    public function test_new_start_generation_clears_stale_drain_activity(): void
    {
        $this->assertFalse(RuntimeActivity::refreshStartGeneration());

        RuntimeActivity::beginRequest('request-1');
        RuntimeActivity::enterDrain();
        $this->assertTrue(RuntimeActivity::refreshStartGeneration());
        $this->assertSame('draining', RuntimeActivity::snapshot()['state']);

        RuntimeActivity::endRequest('request-1');
        RuntimeActivity::requestExit();
        RuntimeActivity::registerLease('abcdef0123456789', 'dashboard');
        RuntimeActivity::beginCommand('queue', 'job-1');
        $this->assertSame('exit_requested', RuntimeActivity::snapshot()['state']);

        config(['runtime.start_generation' => 'generation-b']);
        $this->assertFalse(RuntimeActivity::refreshStartGeneration());

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('accepting', $snapshot['state']);
        $this->assertSame(0, $snapshot['active_requests']);
        $this->assertSame(0, $snapshot['dashboard_leases']);
        $this->assertSame(0, $snapshot['queue_in_flight']);
        $this->assertSame(0, $snapshot['scheduler_in_flight']);
        $this->assertTrue($snapshot['admission_open']);

        $stored = json_decode((string) file_get_contents($this->statePath), true);
        $this->assertSame('generation-b', $stored['start_generation']);
    }

    public function test_same_start_generation_preserves_drain_state(): void
    {
        $this->assertFalse(RuntimeActivity::refreshStartGeneration());

        RuntimeActivity::beginRequest('request-1');
        RuntimeActivity::enterDrain();
        $this->assertTrue(RuntimeActivity::refreshStartGeneration());
        $this->assertSame('draining', RuntimeActivity::snapshot()['state']);
    }

    public function test_absent_start_generation_preserves_legacy_fail_closed_state(): void
    {
        config(['runtime.start_generation' => '']);
        RuntimeActivity::enterDrain();

        $this->assertTrue(RuntimeActivity::refreshStartGeneration());
        $this->assertSame('drained', RuntimeActivity::snapshot()['state']);
    }
}
