<?php

namespace Tests\Feature\Jobs;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Phase 4.6: Job detail intelligence and external apply link safety.
 * - Detail response includes available description/metadata, provenance, sponsorship evidence,
 *   dates, quality indicators, and deterministic match info when available.
 * - Apply URLs are validated as safe http/https only; original source/provenance preserved.
 * - No fabricated information/evidence; no bypass of anti-bot/auth controls.
 */
class JobDetailTest extends TestCase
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

    public function test_job_detail_returns_enriched_payload_with_provenance_sponsorship_evidence_quality_and_match(): void
    {
        $user = User::factory()->create();
        $user->profile()->create(['skills' => ['PHP', 'Laravel'], 'country' => 'DE']);
        $this->loginAs($user);

        $source = JobSource::create(['name' => 'Greenhouse Feed', 'type' => 'greenhouse', 'base_url' => 'https://boards.greenhouse.io/acme']);

        $job = JobListing::create([
            'job_source_id' => $source->id,
            'company_name' => 'ACME GmbH',
            'company_website' => 'https://acme.example',
            'title' => 'Senior PHP Engineer',
            'location' => 'Berlin',
            'country' => 'DE',
            'remote_type' => 'hybrid',
            'employment_type' => 'full-time',
            'salary_min' => 70000,
            'salary_max' => 90000,
            'salary_currency' => 'EUR',
            'salary_period' => 'year',
            'description' => 'Build and maintain APIs.',
            'requirements' => 'PHP, Laravel, SQL required.',
            'required_skills' => ['PHP', 'Laravel'],
            'preferred_skills' => ['Docker'],
            'application_deadline' => now()->addDays(10)->toDateString(),
            'expires_at' => now()->addDays(20)->toDateString(),
            'source_url' => 'https://boards.greenhouse.io/acme/jobs/123',
            'external_id' => '123',
            'sponsorship_status' => 'supported',
            'sponsorship_evidence' => 'Listing states: visa sponsorship available.',
            'posted_at' => now()->subDay(),
        ]);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS);
        $resp->assertStatus(200)
            ->assertJsonPath('job.id', $job->id)
            ->assertJsonPath('job.title', 'Senior PHP Engineer')
            ->assertJsonPath('job.description', 'Build and maintain APIs.')
            ->assertJsonPath('job.company_name', 'ACME GmbH')
            ->assertJsonPath('job.location', 'Berlin')
            ->assertJsonPath('job.country', 'DE')
            ->assertJsonPath('job.employment_type', 'full-time')
            ->assertJsonPath('job.remote_type', 'hybrid')
            ->assertJsonPath('job.salary_min', 70000)
            ->assertJsonPath('job.salary_max', 90000)
            ->assertJsonPath('job.sponsorship_status', 'supported')
            ->assertJsonPath('job.sponsorship_evidence', 'Listing states: visa sponsorship available.')
            ->assertJsonPath('job.source.name', 'Greenhouse Feed')
            ->assertJsonPath('job.source_url', 'https://boards.greenhouse.io/acme/jobs/123')
            ->assertJsonPath('job.external_id', '123')
            ->assertJsonPath('apply_url', 'https://boards.greenhouse.io/acme/jobs/123')
            ->assertJsonPath('apply_url_safe', true);

        $this->assertNotNull($resp->json('job.application_deadline'));
        $this->assertNotNull($resp->json('job.expires_at'));
        $this->assertNotNull($resp->json('job.posted_at'));
        $this->assertNotNull($resp->json('job.data_quality'));
        $this->assertArrayHasKey('quality_issues', $resp->json('job'));

        // Deterministic match info for signed-in user (no paid AI).
        $this->assertIsArray($resp->json('match'));
        $this->assertArrayHasKey('score', $resp->json('match'));
        $this->assertArrayHasKey('matched_skills', $resp->json('match'));
        $this->assertArrayHasKey('missing_skills', $resp->json('match'));
        $this->assertContains('PHP', $resp->json('match.matched_skills'));
    }

    public function test_job_detail_handles_missing_optional_fields_and_unknown_sponsorship_without_fabrication(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $job = JobListing::create([
            'company_name' => 'Beta Inc',
            'title' => 'Engineer',
            'description' => 'Role description.',
            'sponsorship_status' => 'unknown',
            // no source, no URLs, no dates, no salary, no evidence
        ]);

        $resp = $this->getJson("/api/v1/jobs/{$job->id}", self::SPA_HEADERS);
        $resp->assertStatus(200)
            ->assertJsonPath('job.sponsorship_status', 'unknown')
            ->assertJsonPath('job.sponsorship_evidence', null)
            ->assertJsonPath('job.source', null)
            ->assertJsonPath('job.source_url', null)
            ->assertJsonPath('apply_url', null)
            ->assertJsonPath('apply_url_safe', false);

        // No fabricated evidence or URL.
        $this->assertNull($resp->json('job.sponsorship_evidence'));
        $this->assertNull($resp->json('apply_url'));
    }

    public function test_safe_apply_url_allows_http_https_and_rejects_unsafe_or_malformed_urls(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        $httpsJob = JobListing::create([
            'company_name' => 'C1', 'title' => 'T1', 'description' => 'D',
            'source_url' => 'https://example.com/jobs/1',
        ]);
        $httpJob = JobListing::create([
            'company_name' => 'C2', 'title' => 'T2', 'description' => 'D',
            'source_url' => 'http://example.com/jobs/2',
        ]);

        $this->getJson("/api/v1/jobs/{$httpsJob->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('apply_url_safe', true)->assertJsonPath('apply_url', 'https://example.com/jobs/1');
        $this->getJson("/api/v1/jobs/{$httpJob->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('apply_url_safe', true)->assertJsonPath('apply_url', 'http://example.com/jobs/2');

        // Unsafe/malformed stored URLs: original provenance preserved, but not exposed as safe apply URL.
        $unsafe = JobListing::create([
            'company_name' => 'C3', 'title' => 'T3', 'description' => 'D',
            'source_url' => 'javascript:alert(1)',
        ]);
        $malformed = JobListing::create([
            'company_name' => 'C4', 'title' => 'T4', 'description' => 'D',
            'source_url' => 'not a url',
        ]);
        $dataScheme = JobListing::create([
            'company_name' => 'C5', 'title' => 'T5', 'description' => 'D',
            'source_url' => 'data:text/html;base64,abc',
        ]);

        $this->getJson("/api/v1/jobs/{$unsafe->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.source_url', 'javascript:alert(1)')->assertJsonPath('apply_url', null)->assertJsonPath('apply_url_safe', false);
        $this->getJson("/api/v1/jobs/{$malformed->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.source_url', 'not a url')->assertJsonPath('apply_url', null)->assertJsonPath('apply_url_safe', false);
        $this->getJson("/api/v1/jobs/{$dataScheme->id}", self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.source_url', 'data:text/html;base64,abc')->assertJsonPath('apply_url', null)->assertJsonPath('apply_url_safe', false);
    }

    public function test_store_and_update_reject_unsafe_source_url_schemes_but_allow_http_https(): void
    {
        $user = User::factory()->create(['is_admin' => true]);
        $this->loginAs($user);

        $base = [
            'company_name' => 'ACME', 'title' => 'Engineer', 'description' => 'Desc',
        ];

        $this->postJson('/api/v1/jobs', array_merge($base, ['source_url' => 'javascript:alert(1)']), self::SPA_HEADERS)
            ->assertStatus(422)->assertJsonValidationErrors(['source_url']);
        $this->postJson('/api/v1/jobs', array_merge($base, ['source_url' => 'ftp://example.com/job']), self::SPA_HEADERS)
            ->assertStatus(422)->assertJsonValidationErrors(['source_url']);
        $this->postJson('/api/v1/jobs', array_merge($base, ['source_url' => 'not-a-url']), self::SPA_HEADERS)
            ->assertStatus(422)->assertJsonValidationErrors(['source_url']);

        $ok = $this->postJson('/api/v1/jobs', array_merge($base, ['source_url' => 'https://example.com/safe-job']), self::SPA_HEADERS)
            ->assertStatus(201)->assertJsonPath('job.source_url', 'https://example.com/safe-job');
        $id = $ok->json('job.id');

        $this->putJson("/api/v1/jobs/{$id}", ['source_url' => 'javascript:alert(2)'], self::SPA_HEADERS)
            ->assertStatus(422)->assertJsonValidationErrors(['source_url']);
        $this->putJson("/api/v1/jobs/{$id}", ['source_url' => 'http://example.com/updated-job'], self::SPA_HEADERS)
            ->assertStatus(200)->assertJsonPath('job.source_url', 'http://example.com/updated-job');
    }

    public function test_existing_job_discovery_and_application_behavior_regression(): void
    {
        $user = User::factory()->create();
        $this->loginAs($user);

        // Discovery list still works and returns job records.
        $job = JobListing::create([
            'company_name' => 'Globex', 'title' => 'PHP Developer', 'description' => 'Build things',
            'remote_type' => 'remote', 'sponsorship_status' => 'supported',
        ]);
        $list = $this->getJson('/api/v1/jobs?q=PHP&remote_type=remote', self::SPA_HEADERS)->assertStatus(200);
        $this->assertSame($job->id, $list->json('data.0.id'));

        // Application tracking flow preserved.
        $create = $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id, 'status' => 'draft'], self::SPA_HEADERS);
        $create->assertStatus(201)->assertJsonPath('application.job_listing_id', $job->id);

        $this->postJson('/api/v1/applications', ['job_listing_id' => $job->id], self::SPA_HEADERS)->assertStatus(409);
    }
}
