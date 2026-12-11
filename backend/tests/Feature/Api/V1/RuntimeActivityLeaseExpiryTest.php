<?php

namespace Tests\Feature\Api\V1;

use App\Support\RuntimeActivity;
use Tests\TestCase;

/**
 * T-2 regression: a dashboard window killed before its pagehide lease
 * release completed leaves an expired lease behind. Within the grace
 * window expiry stays fail-closed ("unknown" blocks Stop — see
 * RuntimeLeaseTest), but evidence expired for at least 3x its TTL is
 * pruned by snapshot() so Stop can recover without a full restart.
 * Pruning never touches fresh/active evidence.
 */
class RuntimeActivityLeaseExpiryTest extends TestCase
{
    private string $statePath;

    protected function setUp(): void
    {
        parent::setUp();
        $this->statePath = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'applymate-lease-expiry-' . bin2hex(random_bytes(6)) . '.json';
        config([
            'runtime.activity_path' => $this->statePath,
            'runtime.lease_ttl_seconds' => 60,
            'runtime.command_activity_ttl_seconds' => 30,
        ]);
        @unlink($this->statePath);
    }

    protected function tearDown(): void
    {
        @unlink($this->statePath);
        parent::tearDown();
    }

    private function backdate(string $section, string $key, int $expiresAt): void
    {
        $raw = file_get_contents($this->statePath);
        $this->assertIsString($raw);
        $data = json_decode($raw, true);
        $this->assertIsArray($data);
        $data[$section][$key]['expires_at'] = $expiresAt;
        file_put_contents($this->statePath, json_encode($data));
    }

    private function storedLeases(): array
    {
        $data = json_decode((string) file_get_contents($this->statePath), true);

        return is_array($data) ? ($data['leases'] ?? []) : [];
    }

    public function test_recently_expired_lease_still_blocks_as_unknown(): void
    {
        RuntimeActivity::registerLease('aaaaaaaaaaaaaaaa', 'dashboard');
        $this->backdate('leases', 'aaaaaaaaaaaaaaaa', time() - 1);

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame('unknown', $snapshot['state']);
        $this->assertFalse($snapshot['admission_open']);
        $this->assertArrayHasKey('aaaaaaaaaaaaaaaa', $this->storedLeases(), 'within grace: entry kept');
    }

    public function test_long_expired_lease_is_pruned_and_admission_recovers(): void
    {
        RuntimeActivity::registerLease('bbbbbbbbbbbbbbbb', 'dashboard');
        // Expired an hour ago: far beyond the 3x TTL grace window.
        $this->backdate('leases', 'bbbbbbbbbbbbbbbb', time() - 3600);

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame('accepting', $snapshot['state']);
        $this->assertSame(0, $snapshot['dashboard_leases']);
        $this->assertTrue($snapshot['admission_open']);
        $this->assertSame([], $this->storedLeases(), 'long-expired lease pruned from store');
    }

    public function test_long_expired_unknown_lease_is_pruned(): void
    {
        RuntimeActivity::registerLease('cccccccccccccccc', 'dashboard');
        RuntimeActivity::markLeaseUnknown('cccccccccccccccc');
        $this->backdate('leases', 'cccccccccccccccc', time() - 3600);

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame('accepting', $snapshot['state']);
        $this->assertSame([], $this->storedLeases());
    }

    public function test_long_expired_command_is_pruned(): void
    {
        RuntimeActivity::beginCommand('queue', 'queue-generation-old');
        $this->backdate('commands', 'queue-generation-old', time() - 3600);

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame('accepting', $snapshot['state']);
        $this->assertSame(0, $snapshot['queue_in_flight']);
        $this->assertTrue($snapshot['admission_open']);
    }

    public function test_long_stale_request_entry_is_pruned(): void
    {
        RuntimeActivity::beginRequest('stale-request-1');
        $raw = file_get_contents($this->statePath);
        $this->assertIsString($raw);
        $data = json_decode($raw, true);
        $this->assertIsArray($data);
        $data['requests']['stale-request-1'] = time() - 3600;
        file_put_contents($this->statePath, json_encode($data));

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame(0, $snapshot['active_requests']);
        $this->assertSame('accepting', $snapshot['state']);
    }

    public function test_active_lease_is_never_pruned(): void
    {
        RuntimeActivity::registerLease('dddddddddddddddd', 'dashboard');

        $snapshot = RuntimeActivity::snapshot();

        $this->assertSame(1, $snapshot['dashboard_leases']);
        $this->assertSame('accepting', $snapshot['state']);
        $this->assertArrayHasKey('dddddddddddddddd', $this->storedLeases());
    }
}
