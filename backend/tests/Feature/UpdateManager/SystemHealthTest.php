<?php

namespace Tests\Feature\UpdateManager;

use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\File;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class SystemHealthTest extends TestCase
{
    use RefreshDatabase;

    private string $stateDir;

    protected function setUp(): void
    {
        parent::setUp();
        $this->stateDir = sys_get_temp_dir().'/applymate-health-'.bin2hex(random_bytes(6));
        File::ensureDirectoryExists($this->stateDir);
        config(['runtime.state_dir' => $this->stateDir]);
    }

    protected function tearDown(): void
    {
        File::deleteDirectory($this->stateDir);
        parent::tearDown();
    }

    private function writeStatus(array $components, int $updatedAt = 1797157432): void
    {
        File::put($this->stateDir.'/startup-status.json', json_encode([
            'schema' => 1,
            'updated_at' => $updatedAt,
            'components' => $components,
        ]));
    }

    public function test_non_admin_is_forbidden(): void
    {
        Sanctum::actingAs(User::factory()->create(['is_admin' => false]));

        $this->getJson('/api/v1/admin/system-health')->assertStatus(403);
    }

    public function test_admin_gets_live_component_states_without_paths_or_secrets(): void
    {
        $this->writeStatus([
            'mariadb' => ['state' => 'RUNNING', 'message' => '10.11.20-MariaDB on 127.0.0.1:3313'],
            'laravel_api' => ['state' => 'RUNNING', 'message' => 'healthy on 127.0.0.1:8080'],
            'python_worker' => ['state' => 'FAILED', 'message' => 'token=abc123secret C:\\p16\\secret.txt'],
            'unknown_component' => ['state' => 'RUNNING', 'message' => 'ignored'],
        ]);
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $response = $this->getJson('/api/v1/admin/system-health')->assertOk()
            ->assertJsonStructure(['overall', 'checked_at', 'launcher_status_available', 'launcher_updated_at', 'checks']);

        $this->assertTrue($response->json('launcher_status_available'));
        $this->assertSame('degraded', $response->json('overall'));

        $keys = array_column($response->json('checks'), 'key');
        $this->assertContains('database', $keys);
        $this->assertContains('mariadb', $keys);
        $this->assertNotContains('unknown_component', $keys);

        $body = $response->getContent();
        $this->assertStringNotContainsString('abc123secret', $body);
        $this->assertStringNotContainsString('C:\\\\p16', $body);
        $this->assertStringNotContainsString($this->stateDir, $body);
    }

    public function test_missing_launcher_status_is_reported_as_unknown_not_error(): void
    {
        config(['runtime.state_dir' => $this->stateDir.'/missing']);
        Sanctum::actingAs(User::factory()->create(['is_admin' => true]));

        $this->getJson('/api/v1/admin/system-health')
            ->assertOk()
            ->assertJson(['launcher_status_available' => false, 'launcher_updated_at' => null]);
    }
}
