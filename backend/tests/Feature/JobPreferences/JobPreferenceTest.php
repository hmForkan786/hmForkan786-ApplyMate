<?php

namespace Tests\Feature\JobPreferences;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class JobPreferenceTest extends TestCase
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

    public function test_preferences_require_auth(): void
    {
        $this->getJson('/api/v1/job-preferences', self::SPA_HEADERS)->assertStatus(401);
        $this->putJson('/api/v1/job-preferences', [], self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_default_preferences_null(): void
    {
        $this->registerAndLogin();

        $this->getJson('/api/v1/job-preferences', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('preferences', null);
    }

    public function test_save_and_read_preferences(): void
    {
        $this->registerAndLogin();

        $this->putJson('/api/v1/job-preferences', [
            'countries' => ['US', 'UK'],
            'remote_types' => ['remote', 'hybrid'],
            'min_salary' => 80000,
            'salary_currency' => 'USD',
            'sponsorship_preference' => 'supported',
            'min_match_score' => 60,
        ], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->getJson('/api/v1/job-preferences', self::SPA_HEADERS);
        $resp->assertStatus(200)
            ->assertJsonPath('preferences.countries', ['US', 'UK'])
            ->assertJsonPath('preferences.min_salary', 80000)
            ->assertJsonPath('preferences.min_match_score', 60);
    }

    public function test_clear_preferences(): void
    {
        $this->registerAndLogin();

        $this->putJson('/api/v1/job-preferences', ['countries' => ['US']], self::SPA_HEADERS)->assertStatus(200);
        $this->deleteJson('/api/v1/job-preferences', [], self::SPA_HEADERS)->assertStatus(200);

        $this->getJson('/api/v1/job-preferences', self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('preferences', null);
    }

    public function test_validation_rejects_bad_remote_type(): void
    {
        $this->registerAndLogin();

        $this->putJson('/api/v1/job-preferences', [
            'remote_types' => ['teleport'],
        ], self::SPA_HEADERS)->assertStatus(422);
    }

    public function test_user_data_isolation(): void
    {
        $userA = \App\Models\User::factory()->create();
        $userB = \App\Models\User::factory()->create();

        \App\Models\JobSearchPreference::create([
            'user_id' => $userA->id,
            'countries' => ['US'],
        ]);

        $this->assertNull(\App\Models\JobSearchPreference::where('user_id', $userB->id)->first());

        $this->actingAs($userA);
        $this->getJson('/api/v1/job-preferences', self::SPA_HEADERS)
            ->assertStatus(200);
    }

    public function test_use_preferences_filters_jobs(): void
    {
        $this->registerAndLogin();

        \App\Models\JobListing::create(['company_name' => 'A', 'title' => 'J1', 'description' => 'd', 'country' => 'US', 'remote_type' => 'remote']);
        \App\Models\JobListing::create(['company_name' => 'B', 'title' => 'J2', 'description' => 'd', 'country' => 'UK', 'remote_type' => 'on_site']);

        $this->putJson('/api/v1/job-preferences', [
            'countries' => ['US'],
            'remote_types' => ['remote'],
        ], self::SPA_HEADERS)->assertStatus(200);

        $resp = $this->getJson('/api/v1/jobs?use_preferences=1', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertCount(1, $resp->json('data'));
        $this->assertSame('US', $resp->json('data.0.country'));
    }
}
