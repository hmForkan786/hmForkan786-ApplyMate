<?php

namespace Tests\Feature\Api\V1;

use App\Models\User;
use App\Support\RuntimeActivity;
use Illuminate\Support\Facades\Hash;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class RuntimeLeaseTest extends TestCase
{
    private string $statePath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->statePath = sys_get_temp_dir().DIRECTORY_SEPARATOR.'applymate-lease-'.bin2hex(random_bytes(6)).'.json';
        config([
            'runtime.activity_path' => $this->statePath,
            'runtime.control_hash' => hash('sha256', 'test-control-credential'),
            'runtime.self_exit_enabled' => false,
        ]);
        @unlink($this->statePath);
    }

    protected function tearDown(): void
    {
        @unlink($this->statePath);
        parent::tearDown();
    }

    private function authenticate(): void
    {
        Sanctum::actingAs(User::factory()->make([
            'name' => 'Lease Tester',
            'email' => 'lease@example.test',
            'password' => Hash::make('unused-test-password'),
        ]));
    }

    private function control(string $method, string $path)
    {
        return $this->withHeader('X-Runtime-Control', 'test-control-credential')->json($method, $path);
    }

    public function test_lease_register_heartbeat_and_release_lifecycle(): void
    {
        $this->authenticate();

        $this->postJson('/api/v1/runtime/session/register', [
            'client_id' => 'aaaaaaaaaaaaaaaa',
            'kind' => 'dashboard',
        ])->assertStatus(200)->assertJson(['success' => true]);

        $this->assertSame(1, RuntimeActivity::snapshot()['dashboard_leases']);

        $this->postJson('/api/v1/runtime/session/heartbeat', [
            'client_id' => 'aaaaaaaaaaaaaaaa',
        ])->assertStatus(200)->assertJson(['success' => true]);

        $this->assertSame(1, RuntimeActivity::snapshot()['dashboard_leases']);

        $this->postJson('/api/v1/runtime/session/release', [
            'client_id' => 'aaaaaaaaaaaaaaaa',
        ])->assertStatus(200)->assertJson(['success' => true]);

        $this->assertSame(0, RuntimeActivity::snapshot()['dashboard_leases']);
    }

    public function test_heartbeat_for_unknown_client_does_not_create_a_lease(): void
    {
        $this->authenticate();

        $this->postJson('/api/v1/runtime/session/heartbeat', [
            'client_id' => 'cccccccccccccccc',
        ])->assertStatus(200)->assertJson(['success' => true]);

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame(0, $snapshot['dashboard_leases']);
        $this->assertSame('accepting', $snapshot['state']);
    }

    public function test_releasing_one_lease_does_not_affect_another(): void
    {
        $this->authenticate();

        foreach (['dddddddddddddddd', 'eeeeeeeeeeeeeeee'] as $id) {
            RuntimeActivity::registerLease($id, 'dashboard');
        }
        $this->assertSame(2, RuntimeActivity::snapshot()['dashboard_leases']);

        $this->postJson('/api/v1/runtime/session/release', ['client_id' => 'dddddddddddddddd'])
            ->assertStatus(200);

        $this->assertSame(1, RuntimeActivity::snapshot()['dashboard_leases']);
    }

    public function test_expired_lease_is_reported_unknown_and_blocks_stop(): void
    {
        RuntimeActivity::registerLease('ffffffffffffffff', 'dashboard');

        $raw = file_get_contents($this->statePath);
        $this->assertIsString($raw);
        $data = json_decode($raw, true);
        $this->assertIsArray($data);
        $data['leases']['ffffffffffffffff']['expires_at'] = time() - 1;
        file_put_contents($this->statePath, json_encode($data));

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('unknown', $snapshot['state']);
        $this->assertSame(0, $snapshot['dashboard_leases']);
        $this->assertFalse($snapshot['admission_open']);

        $this->control('GET', '/api/v1/runtime/activity')
            ->assertStatus(200)
            ->assertJson(['state' => 'unknown']);
    }

    public function test_mark_unknown_lease_blocks_stop_even_without_active_count(): void
    {
        $this->authenticate();
        RuntimeActivity::registerLease('1111111111111111', 'dashboard');

        $this->postJson('/api/v1/runtime/session/unknown', ['client_id' => '1111111111111111'])
            ->assertStatus(200)
            ->assertJson(['state' => 'unknown']);

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('unknown', $snapshot['state']);
        $this->assertSame(0, $snapshot['dashboard_leases']);
    }

    public function test_unauthenticated_lease_registration_is_rejected(): void
    {
        $this->postJson('/api/v1/runtime/session/register', [
            'client_id' => '2222222222222222',
            'kind' => 'dashboard',
        ])->assertStatus(401);
    }

    public function test_control_header_alone_cannot_register_a_lease(): void
    {
        $this->withHeader('X-Runtime-Control', 'test-control-credential')
            ->postJson('/api/v1/runtime/session/register', [
                'client_id' => '3333333333333333',
                'kind' => 'dashboard',
            ])->assertStatus(401);
    }

    public function test_command_activity_counts_are_exposed_and_released(): void
    {
        $this->authenticate();
        RuntimeActivity::beginCommand('queue', 'queue-generation-1');
        RuntimeActivity::beginCommand('scheduler', 'scheduler-generation-1');

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame(1, $snapshot['queue_in_flight']);
        $this->assertSame(1, $snapshot['scheduler_in_flight']);
        $this->control('GET', '/api/v1/runtime/activity')
            ->assertStatus(200)
            ->assertJson([
                'queue_in_flight' => 1,
                'scheduler_in_flight' => 1,
            ]);

        RuntimeActivity::endCommand('queue-generation-1');
        RuntimeActivity::endCommand('scheduler-generation-1');
        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame(0, $snapshot['queue_in_flight']);
        $this->assertSame(0, $snapshot['scheduler_in_flight']);
    }

    public function test_stale_command_activity_is_unknown_not_idle(): void
    {
        $this->authenticate();
        RuntimeActivity::beginCommand('queue', 'queue-generation-2');
        $raw = file_get_contents($this->statePath);
        $this->assertIsString($raw);
        $data = json_decode($raw, true);
        $this->assertIsArray($data);
        $data['commands']['queue-generation-2']['expires_at'] = time() - 1;
        file_put_contents($this->statePath, json_encode($data));

        $snapshot = RuntimeActivity::snapshot();
        $this->assertSame('unknown', $snapshot['state']);
        $this->assertSame(0, $snapshot['queue_in_flight']);
        $this->assertFalse($snapshot['admission_open']);
        $this->control('GET', '/api/v1/runtime/activity')
            ->assertStatus(200)
            ->assertJson(['state' => 'unknown']);
    }
}
