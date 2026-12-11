<?php

namespace Tests\Feature\Jobs;

use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class JobMatchingTest extends TestCase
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

    private function makeJob(array $overrides = []): \App\Models\JobListing
    {
        return \App\Models\JobListing::create(array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build PHP APIs.',
            'requirements' => 'Requires PHP, Laravel, SQL.',
            'location' => 'Remote',
            'country' => 'US',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'sponsorship_status' => 'supported',
        ], $overrides));
    }

    public function test_recommended_requires_authentication(): void
    {
        $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS)->assertStatus(401);
    }

    public function test_recommended_returns_scored_jobs(): void
    {
        $user = $this->registerAndLogin();

        // Profile with PHP skill
        $profile = $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);

        $this->makeJob(['title' => 'Backend Engineer', 'requirements' => 'PHP, Laravel, SQL']);

        $resp = $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $this->assertNotEmpty($resp->json('data'));
        $row = $resp->json('data.0');
        $this->assertArrayHasKey('match', $row);
        $this->assertGreaterThanOrEqual(0, $row['match']['score']);
        $this->assertLessThanOrEqual(100, $row['match']['score']);
        $this->assertContains('PHP', $row['match']['matched_skills']);
    }

    public function test_recommended_excludes_applied_by_default(): void
    {
        $user = $this->registerAndLogin();
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'US']);

        $job1 = $this->makeJob(['title' => 'Job One']);
        $job2 = $this->makeJob(['title' => 'Job Two']);

        // Apply to job1
        $this->postJson('/api/v1/applications', ['job_listing_id' => $job1->id], self::SPA_HEADERS)->assertStatus(201);

        $resp = $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $ids = collect($resp->json('data'))->pluck('job.id')->all();
        $this->assertNotContains($job1->id, $ids);
        $this->assertContains($job2->id, $ids);

        // include_applied=1 brings it back
        $resp2 = $this->getJson('/api/v1/jobs/recommended?include_applied=1', self::SPA_HEADERS);
        $ids2 = collect($resp2->json('data'))->pluck('job.id')->all();
        $this->assertContains($job1->id, $ids2);
    }

    public function test_recommended_missing_profile_data_still_works(): void
    {
        $this->registerAndLogin();
        // No profile, no skills
        $this->makeJob();

        $resp = $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $row = $resp->json('data.0');
        $this->assertNotEmpty($row['match']['warnings']);
    }

    public function test_recommended_ranking_by_score(): void
    {
        $user = $this->registerAndLogin();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'US']);

        $high = $this->makeJob(['title' => 'PHP Laravel Engineer', 'requirements' => 'PHP, Laravel, SQL.']);
        $low = $this->makeJob(['title' => 'Marketing Manager', 'requirements' => 'Marketing, SEO.', 'company_name' => 'Other']);

        $resp = $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS);
        $resp->assertStatus(200);
        $first = $resp->json('data.0.job.id');
        $this->assertSame($high->id, $first);
    }

    public function test_missing_skills_reported(): void
    {
        $user = $this->registerAndLogin();
        $user->profile()->create(['skills' => ['PHP'], 'country' => 'US']);

        $this->makeJob(['requirements' => 'PHP, Laravel, Docker.']);

        $resp = $this->getJson('/api/v1/jobs/recommended', self::SPA_HEADERS);
        $row = $resp->json('data.0');
        $this->assertContains('Laravel', $row['match']['missing_skills']);
        $this->assertContains('Docker', $row['match']['missing_skills']);
    }
}
