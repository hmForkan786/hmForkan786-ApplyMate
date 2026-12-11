<?php

namespace Tests\Feature;

use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Rate limiting (Step 1): named limiters from config/rate_limits.php.
 * - Global `api` limiter is keyed per authenticated user.
 * - Stricter `api-import` / `api-ai` quotas guard import, discovery and
 *   AI analyze/generation endpoints.
 * - Exceeding a limit returns a JSON 429 with a Retry-After header.
 * - One user's quota does not affect another user.
 */
class RateLimitingTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertOk();
    }

    public function test_global_api_limiter_returns_json_429_with_retry_after(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        config(['rate_limits.api_per_minute' => 3]);

        for ($i = 0; $i < 3; $i++) {
            $this->getJson('/api/v1/jobs')->assertOk();
        }

        $response = $this->getJson('/api/v1/jobs');
        $response->assertStatus(429);
        $response->assertHeader('Retry-After');
        $response->assertJsonStructure(['message']);
    }

    public function test_rate_limit_is_per_user(): void
    {
        $userA = User::factory()->create();
        $userB = User::factory()->create();

        // actingAs (not a second login POST) switches the guard user without
        // consuming the first user's quota on a login request.
        $this->actingAs($userA);
        config(['rate_limits.api_per_minute' => 2]);

        $this->getJson('/api/v1/jobs')->assertOk();
        $this->getJson('/api/v1/jobs')->assertOk();
        $this->getJson('/api/v1/jobs')->assertStatus(429);

        // A different authenticated user has an independent quota.
        $this->actingAs($userB);
        $this->getJson('/api/v1/jobs')->assertOk();
    }

    public function test_import_limiter_enforces_stricter_quota(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        config([
            'rate_limits.api_per_minute' => 1000,
            'rate_limits.import_per_minute' => 2,
        ]);

        // Empty payloads fail validation inside the controller, but the
        // throttle middleware counts the hit either way.
        $this->postJson('/api/v1/job-source-library/import/preview', [])
            ->assertStatus(422);
        $this->postJson('/api/v1/job-source-library/import/preview', [])
            ->assertStatus(422);

        $response = $this->postJson('/api/v1/job-source-library/import/preview', []);
        $response->assertStatus(429);
        $response->assertHeader('Retry-After');
        $response->assertJsonStructure(['message']);
    }

    public function test_ai_limiter_enforces_stricter_quota(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        config([
            'rate_limits.api_per_minute' => 1000,
            'rate_limits.ai_per_minute' => 2,
        ]);

        $this->postJson('/api/v1/profile/resume-analysis/analyze', [])
            ->assertStatus(422);
        $this->postJson('/api/v1/profile/resume-analysis/analyze', [])
            ->assertStatus(422);

        $response = $this->postJson('/api/v1/profile/resume-analysis/analyze', []);
        $response->assertStatus(429);
        $response->assertHeader('Retry-After');
        $response->assertJsonStructure(['message']);
    }
}
