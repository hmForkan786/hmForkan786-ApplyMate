<?php

namespace Tests\Feature\Ai;

use App\Models\AiSetting;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class AiSafetyApiTest extends TestCase
{
    use RefreshDatabase;

    private const HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function login(bool $admin): void
    {
        $user = \App\Models\User::factory()->create(['is_admin' => $admin]);
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::HEADERS)->assertStatus(200);
    }

    public function test_models_endpoint_requires_admin(): void
    {
        $this->login(false);
        $this->getJson('/api/v1/ai/models', self::HEADERS)->assertStatus(403);
    }

    public function test_admin_reads_model_status_without_any_secret(): void
    {
        AiSetting::current()->update(['api_keys' => ['openrouter' => 'secret-should-never-appear']]);
        $this->login(true);

        $response = $this->getJson('/api/v1/ai/settings', self::HEADERS);
        $response->assertStatus(200)
            ->assertJsonStructure([
                'model_status',
                'safety',
                'usage_summary',
                'configuration_version',
            ]);

        $json = json_encode($response->json());
        $this->assertStringNotContainsString('secret-should-never-appear', (string) $json);
        $this->assertStringNotContainsString('secret-should', (string) $json);
    }

    public function test_models_endpoint_does_not_expose_a_key(): void
    {
        AiSetting::current()->update(['api_keys' => ['openrouter' => 'secret-should-never-appear']]);
        $this->login(true);

        $response = $this->getJson('/api/v1/ai/models', self::HEADERS);
        $response->assertStatus(200);
        $this->assertStringNotContainsString('secret-should-never-appear', (string) json_encode($response->json()));
    }

    public function test_blocked_model_cannot_be_saved_when_enforcement_is_active(): void
    {
        config()->set('ai_safety.policy.enforce', true);
        config()->set('ai_safety.catalog.live_enabled', false);
        $this->login(true);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'openrouter',
            'active_model' => 'example/paid-model',
        ], self::HEADERS)->assertStatus(422)
            ->assertJsonPath('decision', 'BLOCKED_UNAVAILABLE_MODEL');

        $this->assertSame('openai/gpt-4o-mini', AiSetting::current()->active_model);
    }

    public function test_unknown_cost_is_not_reported_as_zero(): void
    {
        $this->login(true);

        $response = $this->getJson('/api/v1/ai/usage', self::HEADERS);
        $response->assertStatus(200)
            ->assertJsonPath('summary.estimated_cost', null)
            ->assertJsonPath('summary.estimated_cost_known', false)
            ->assertJsonPath('summary.actual_reported_cost', null);

        \App\Models\AiUsageLog::create([
            'provider' => 'mock',
            'operation' => 'test',
            'success' => true,
            'estimated_cost' => 0.5,
        ]);

        $this->getJson('/api/v1/ai/usage', self::HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('summary.estimated_cost', 0.5)
            ->assertJsonPath('summary.estimated_cost_known', true);
    }

    public function test_provider_changes_still_work_with_enforcement_pending(): void
    {
        config()->set('ai_safety.policy.enforce', false);
        $this->login(true);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
            'active_model' => 'mock-model',
        ], self::HEADERS)->assertStatus(200);

        $this->assertSame('mock', AiSetting::current()->active_provider);
    }
}
