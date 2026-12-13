<?php

namespace Tests\Feature\Api\V1;

use App\Support\RuntimeActivity;
use Tests\TestCase;

class RuntimeControlExitTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();
        config([
            'runtime.control_hash' => hash('sha256', 'test-control-credential'),
            'runtime.self_exit_enabled' => false,
        ]);
        @unlink(RuntimeActivity::path());
    }

    protected function tearDown(): void
    {
        @unlink(RuntimeActivity::path());
        parent::tearDown();
    }

    private function control(string $method, string $path)
    {
        return $this->withHeader('X-Runtime-Control', 'test-control-credential')
            ->json($method, $path);
    }

    public function test_exit_is_rejected_before_drain(): void
    {
        $response = $this->control('POST', '/api/v1/runtime/exit');
        $response->assertStatus(409)->assertJson(['error' => 'not_drained']);
    }

    public function test_exit_is_rejected_while_application_requests_remain(): void
    {
        RuntimeActivity::beginRequest('request-1');
        RuntimeActivity::enterDrain();
        $this->assertSame('draining', RuntimeActivity::snapshot()['state']);

        $response = $this->control('POST', '/api/v1/runtime/exit');
        $response->assertStatus(409)->assertJson(['error' => 'not_drained']);
    }

    public function test_drain_refreshes_stale_previous_generation(): void
    {
        config(['runtime.start_generation' => 'old-generation']);
        RuntimeActivity::enterDrain();
        RuntimeActivity::requestExit();
        $this->assertSame('exit_requested', RuntimeActivity::snapshot()['state']);

        config(['runtime.start_generation' => 'new-generation']);
        $response = $this->control('POST', '/api/v1/runtime/drain');
        $response->assertStatus(200)->assertJson([
            'status' => 'draining',
            'accepted' => true,
        ]);
        $this->assertSame('drained', RuntimeActivity::snapshot()['state']);
        $this->assertSame(0, RuntimeActivity::snapshot()['active_requests']);
    }

    public function test_drain_keeps_waiting_for_active_application_requests(): void
    {
        RuntimeActivity::beginRequest('application-request');
        $response = $this->control('POST', '/api/v1/runtime/drain');
        $response->assertStatus(200)->assertJson(['status' => 'draining']);
        $this->assertSame('draining', RuntimeActivity::snapshot()['state']);

        RuntimeActivity::endRequest('application-request');
        $this->assertSame('drained', RuntimeActivity::snapshot()['state']);
    }

    public function test_unauthorized_exit_is_rejected(): void
    {
        RuntimeActivity::enterDrain();
        $this->json('POST', '/api/v1/runtime/exit')
            ->assertStatus(401)
            ->assertJson(['error' => 'unauthorized']);
    }

    public function test_unknown_lease_blocks_stop(): void
    {
        RuntimeActivity::registerLease('abcdef0123456789', 'dashboard');
        RuntimeActivity::markLeaseUnknown('abcdef0123456789');
        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('unknown', $snapshot['state']);
        $this->assertSame(0, $snapshot['dashboard_leases']);
    }

    public function test_unreadable_activity_storage_fails_closed(): void
    {
        config(['runtime.activity_path' => storage_path('app')]);
        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('unknown', $snapshot['state']);
        $this->assertTrue($snapshot['unavailable']);
        $this->assertTrue(RuntimeActivity::isDraining());
        RuntimeActivity::beginRequest('should-not-throw');
        RuntimeActivity::endRequest('should-not-throw');
    }

    public function test_authenticated_unknown_lease_endpoint(): void
    {
        $response = $this->withHeader('X-Runtime-Control', 'test-control-credential')
            ->json('POST', '/api/v1/runtime/session/unknown', ['client_id' => 'abcdef0123456789']);
        // Lease routes are Sanctum-protected, so an unauthenticated control
        // credential alone must not create a lease state.
        $response->assertStatus(401);
    }

    public function test_exit_response_is_delivered_and_exit_requested_after_drain(): void
    {
        RuntimeActivity::enterDrain();
        $response = $this->control('POST', '/api/v1/runtime/exit');

        $response->assertStatus(200)->assertJson([
            'status' => 'exit_requested',
            'accepted' => true,
        ]);
        $this->assertSame('exit_requested', RuntimeActivity::snapshot()['state']);
    }
}
