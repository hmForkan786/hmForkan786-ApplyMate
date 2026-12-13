<?php

namespace Tests\Feature\Jobs;

use App\Models\JobListing;
use App\Models\User;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * F2 regression: the frontend serializes booleans as 1/0 for the discovery
 * endpoints. These tests prove the accepted wire format, that the backend
 * default still applies when the parameter is omitted, and that Laravel's
 * boolean validation has not been weakened (literal "true"/"false" stay
 * rejected). No external services are used.
 */
class JobBooleanQueryTest extends TestCase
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
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeJob(): JobListing
    {
        return JobListing::create([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build reliable PHP APIs and services.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'posted_at' => Carbon::now()->subDays(2),
        ]);
    }

    public function test_enabled_boolean_is_sent_as_one_and_returns_jobs(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $job = $this->makeJob();

        $response = $this->getJson('/api/v1/jobs?use_preferences=1&include_expired=1', self::SPA_HEADERS);

        $response->assertStatus(200);
        $this->assertSame(1, $response->json('total'));
        $this->assertSame($job->id, $response->json('data.0.id'));
    }

    public function test_disabled_boolean_is_sent_as_zero_and_returns_jobs(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $job = $this->makeJob();

        $response = $this->getJson('/api/v1/jobs?use_preferences=0&include_expired=0', self::SPA_HEADERS);

        $response->assertStatus(200);
        $this->assertSame(1, $response->json('total'));
        $this->assertSame($job->id, $response->json('data.0.id'));
    }

    public function test_omitted_boolean_uses_the_backend_default_and_returns_jobs(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $job = $this->makeJob();

        $response = $this->getJson('/api/v1/jobs', self::SPA_HEADERS);

        $response->assertStatus(200);
        $this->assertSame(1, $response->json('total'));
        $this->assertSame($job->id, $response->json('data.0.id'));
    }

    public function test_recommended_endpoint_accepts_the_same_one_zero_booleans(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);
        $this->makeJob();

        $this->getJson('/api/v1/jobs/recommended?use_preferences=1&include_expired=0', self::SPA_HEADERS)
            ->assertStatus(200);
        $this->getJson('/api/v1/jobs/recommended?use_preferences=0&include_expired=1', self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_literal_true_and_false_are_still_rejected(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $this->getJson('/api/v1/jobs?use_preferences=true', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors('use_preferences');

        $this->getJson('/api/v1/jobs?include_expired=false', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors('include_expired');

        $this->getJson('/api/v1/jobs/recommended?use_preferences=true', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors('use_preferences');
    }

    public function test_non_boolean_values_are_still_rejected(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $this->getJson('/api/v1/jobs?use_preferences=2', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors('use_preferences');
        $this->getJson('/api/v1/jobs?include_expired=yes', self::SPA_HEADERS)
            ->assertStatus(422)
            ->assertJsonValidationErrors('include_expired');
    }
}
