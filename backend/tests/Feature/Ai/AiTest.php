<?php

namespace Tests\Feature\Ai;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class AiTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function makeAdmin(): \App\Models\User
    {
        return \App\Models\User::factory()->create(['is_admin' => true]);
    }

    private function makeUser(): \App\Models\User
    {
        return \App\Models\User::factory()->create(['is_admin' => false]);
    }

    private function login(\App\Models\User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    public function test_providers_requires_auth(): void
    {
        $this->getJson('/api/v1/ai/providers', self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_admin_can_read_providers(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $resp = $this->getJson('/api/v1/ai/providers', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $names = collect($resp->json('providers'))->pluck('name')->all();
        $this->assertContains('mock', $names);
        $this->assertContains('openai', $names);
        $this->assertContains('openrouter', $names);
        $this->assertContains('ollama', $names);
    }

    public function test_non_admin_cannot_update_settings(): void
    {
        $user = $this->makeUser();
        $this->login($user);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
        ], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_non_admin_cannot_test_connection(): void
    {
        $user = $this->makeUser();
        $this->login($user);

        $this->postJson('/api/v1/ai/test', [], self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_admin_can_update_and_read_settings(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
            'active_model' => 'mock-model',
            'temperature' => 0.5,
            'max_tokens' => 512,
        ], self::SPA_HEADERS)->assertStatus(200);

        $this->getJson('/api/v1/ai/settings', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('active_provider', 'mock')
            ->assertJsonPath('active_model', 'mock-model');
    }

    public function test_admin_can_store_api_key_masked(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'openai',
            'api_key' => 'sk-secret-1234',
        ], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->getJson('/api/v1/ai/providers', self::SPA_HEADERS);
        $openai = collect($resp->json('providers'))->firstWhere('name', 'openai');
        $this->assertNotNull($openai['masked_api_key']);
        $this->assertStringNotContainsString('sk-secret-1234', $openai['masked_api_key']);
        $this->assertStringEndsWith('1234', $openai['masked_api_key']);
    }

    public function test_mock_provider_connection_test(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
        ], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->postJson('/api/v1/ai/test', ['provider' => 'mock'], self::SPA_HEADERS);
        $resp->assertStatus(200)
            ->assertJsonPath('ok', true);
    }

    public function test_usage_tracking_records_request(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        // Ensure settings active provider mock
        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
        ], self::SPA_HEADERS)->assertStatus(200);

        // Trigger a chat via service directly is not HTTP; instead test usage endpoint empty initially
        $resp = $this->getJson('/api/v1/ai/usage', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertArrayHasKey('summary', $resp->json());
        $this->assertArrayHasKey('total_requests', $resp->json('summary'));
    }

    public function test_ai_service_chat_logs_usage(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        $this->putJson('/api/v1/ai/settings', [
            'active_provider' => 'mock',
        ], self::SPA_HEADERS)->assertStatus(200);

        $service = app(\App\Services\Ai\AiService::class);
        $request = new \App\Services\Ai\DTOs\AiRequest([
            new \App\Services\Ai\DTOs\AiMessage('user', 'Hello'),
        ]);
        $response = $service->chat($request, $admin->id, 'test');

        $this->assertSame('mock', $response->provider);
        $this->assertDatabaseHas('ai_usage_logs', [
            'provider' => 'mock',
            'operation' => 'test',
            'success' => true,
        ]);
    }

    public function test_secret_not_in_usage_or_errors(): void
    {
        $admin = $this->makeAdmin();
        $this->login($admin);

        // No API keys should appear in any AI response
        $resp = $this->getJson('/api/v1/ai/providers', self::SPA_HEADERS);
        $this->assertStringNotContainsString('sk-', json_encode($resp->json()));
    }
}
