<?php

namespace Tests\Feature\Jobs;

use App\Models\JobListing;
use App\Models\User;
use Carbon\Carbon;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Symfony\Component\Yaml\Yaml;
use Tests\TestCase;

/**
 * Step 6 contract tests: pin the current Jobs API wire shapes (documented
 * in docs/openapi.yaml) so accidental envelope changes fail loudly. The
 * paginator envelope on list endpoints and the {job, match} wrapper on
 * the detail endpoint are the backward-compatible contract.
 */
class JobsApiContractTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private const JOB_KEYS = [
        'id', 'company_name', 'title', 'description', 'lifecycle_status',
        'lifecycle_label', 'is_active_listing', 'freshness',
    ];

    private function loginAs(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeJob(array $overrides = []): JobListing
    {
        return JobListing::create(array_merge([
            'company_name' => 'ACME Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build reliable PHP APIs and services.',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'remote',
            'employment_type' => 'full-time',
            'posted_at' => Carbon::now()->subDays(2),
        ], $overrides));
    }

    public function test_index_contract_is_paginator_envelope_with_job_rows(): void
    {
        $user = User::factory()->create();
        $this->makeJob();
        $this->loginAs($user);

        $response = $this->getJson('/api/v1/jobs')->assertOk();

        $response->assertJsonStructure([
            'current_page', 'per_page', 'total', 'last_page',
            'data' => ['*' => self::JOB_KEYS],
        ]);
    }

    public function test_recommended_contract_is_paginator_envelope(): void
    {
        $user = User::factory()->create();
        $this->makeJob();
        $this->loginAs($user);

        $response = $this->getJson('/api/v1/jobs/recommended')->assertOk();

        $response->assertJsonStructure([
            'current_page', 'per_page', 'total', 'data',
        ]);
    }

    public function test_show_contract_wraps_job_match_and_apply_fields(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob();
        $this->loginAs($user);

        $response = $this->getJson("/api/v1/jobs/{$job->id}")->assertOk();

        $response->assertJsonStructure([
            'job' => self::JOB_KEYS,
            'match', 'apply_url', 'apply_url_safe',
        ]);
        $this->assertSame($job->id, $response->json('job.id'));
        $this->assertArrayHasKey('score', (array) $response->json('match'));
    }

    public function test_store_contract_returns_201_job_envelope(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $response = $this->postJson('/api/v1/jobs', [
            'company_name' => 'New Co',
            'title' => 'Designer',
            'description' => 'Design interfaces.',
            'location' => 'London',
            'country' => 'GB',
            'employment_type' => 'full-time',
        ])->assertStatus(201);

        $response->assertJsonStructure(['job' => self::JOB_KEYS]);
    }

    public function test_saved_contract_wraps_jobs_array(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob();
        $this->loginAs($user);

        $this->postJson("/api/v1/jobs/{$job->id}/save")->assertOk();

        $this->getJson('/api/v1/jobs/saved')->assertOk()
            ->assertJsonStructure(['jobs' => ['*' => self::JOB_KEYS]]);
    }

    public function test_assessment_and_eligibility_404_contracts(): void
    {
        $user = User::factory()->create();
        $job = $this->makeJob();
        $this->loginAs($user);

        $this->getJson("/api/v1/jobs/{$job->id}/assessment")->assertNotFound()
            ->assertJsonStructure(['message']);
        $this->getJson("/api/v1/jobs/{$job->id}/eligibility")->assertNotFound()
            ->assertJsonStructure(['message']);
    }

    public function test_openapi_spec_covers_all_sixteen_jobs_routes(): void
    {
        $path = base_path('../docs/openapi.yaml');
        $this->assertFileExists($path);

        $spec = Yaml::parseFile($path);
        $this->assertSame('3.0.3', $spec['openapi']);
        $this->assertArrayHasKey('paths', $spec);

        $expected = [
            ['/api/v1/jobs', 'get'], ['/api/v1/jobs', 'post'],
            ['/api/v1/jobs/recommended', 'get'],
            ['/api/v1/jobs/saved', 'get'],
            ['/api/v1/jobs/{job}', 'get'], ['/api/v1/jobs/{job}', 'put'], ['/api/v1/jobs/{job}', 'delete'],
            ['/api/v1/jobs/{job}/save', 'post'], ['/api/v1/jobs/{job}/save', 'delete'],
            ['/api/v1/jobs/{job}/analyze', 'post'],
            ['/api/v1/jobs/{job}/assess', 'post'],
            ['/api/v1/jobs/{job}/assessment', 'get'],
            ['/api/v1/jobs/{job}/eligibility', 'get'], ['/api/v1/jobs/{job}/eligibility', 'post'],
            ['/api/v1/jobs/{job}/readiness', 'get'],
            ['/api/v1/jobs/{job}/workflow', 'get'],
        ];

        foreach ($expected as [$routePath, $method]) {
            $this->assertArrayHasKey($routePath, $spec['paths'], "OpenAPI missing path {$routePath}");
            $this->assertArrayHasKey($method, $spec['paths'][$routePath], "OpenAPI missing {$method} {$routePath}");
            $this->assertArrayHasKey('responses', $spec['paths'][$routePath][$method]);
        }

        foreach (['Job', 'JobInput', 'PaginatedJobs', 'JobDetailResponse', 'ErrorResponse'] as $schema) {
            $this->assertArrayHasKey($schema, $spec['components']['schemas'], "OpenAPI missing schema {$schema}");
        }
    }
}
