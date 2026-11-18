<?php

namespace Tests\Feature\JobImport;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Regression coverage for the Phase 4.0 job discovery pipeline plus the
 * Phase 4.1 diagnostics/health additions. These tests exercise the real
 * import service through the admin API rather than duplicating logic.
 */
class JobQualityTest extends TestCase
{
    use RefreshDatabase;

    private const SPA_HEADERS = [
        'Referer' => 'http://127.0.0.1:8088/',
        'Origin' => 'http://127.0.0.1:8088',
    ];

    private function makeAdmin(): User
    {
        return User::factory()->create(['is_admin' => true]);
    }

    private function login(User $user): void
    {
        $this->postJson('/api/v1/auth/login', [
            'email' => $user->email,
            'password' => 'password',
        ], self::SPA_HEADERS)->assertStatus(200);
    }

    private function makeSource(array $overrides = []): JobSource
    {
        return JobSource::create(array_merge([
            'name' => 'JSON Source',
            'type' => 'json_api',
            'enabled' => true,
            'config' => ['endpoint' => 'https://example.com/api/jobs'],
        ], $overrides));
    }

    private function fakeJobs(array $items): void
    {
        Http::fake([
            'example.com/*' => Http::response(['jobs' => $items], 200),
        ]);
    }

    private function runImport(JobSource $source): \Illuminate\Testing\TestResponse
    {
        return $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
    }

    public function test_import_normalizes_core_fields(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([[
            'title' => '  Senior   Backend Engineer  ',
            'company' => '  ACME   Corp ',
            'location' => '  Berlin  ',
            'country' => 'Germany',
            'description' => 'Build   APIs.',
            'employment_type' => 'Full Time',
            'url' => 'https://example.com/jobs/1',
        ]]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.status', 'completed');

        $job = JobListing::firstOrFail();
        $this->assertSame('Senior Backend Engineer', $job->title);
        $this->assertSame('ACME Corp', $job->company_name);
        $this->assertSame('Berlin', $job->location);
        $this->assertSame('Germany', $job->country);
        $this->assertSame('full-time', $job->employment_type);
        $this->assertSame('Build APIs.', $job->description);
    }

    public function test_employment_types_are_normalized(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([
            ['title' => 'A', 'company' => 'X', 'description' => 'd', 'employment_type' => 'full_time', 'url' => 'https://example.com/a'],
            ['title' => 'B', 'company' => 'X', 'description' => 'd', 'employment_type' => 'Part Time', 'url' => 'https://example.com/b'],
            ['title' => 'C', 'company' => 'X', 'description' => 'd', 'employment_type' => 'Contractor', 'url' => 'https://example.com/c'],
            ['title' => 'D', 'company' => 'X', 'description' => 'd', 'employment_type' => 'Intern', 'url' => 'https://example.com/d'],
            ['title' => 'E', 'company' => 'X', 'description' => 'd', 'employment_type' => 'Temporary', 'url' => 'https://example.com/e'],
        ]);

        $this->runImport($source)->assertStatus(200);

        $this->assertSame('full-time', JobListing::where('title', 'A')->value('employment_type'));
        $this->assertSame('part-time', JobListing::where('title', 'B')->value('employment_type'));
        $this->assertSame('contract', JobListing::where('title', 'C')->value('employment_type'));
        $this->assertSame('internship', JobListing::where('title', 'D')->value('employment_type'));
        $this->assertSame('contract', JobListing::where('title', 'E')->value('employment_type'));
    }

    public function test_salary_ranges_are_parsed_when_reliable(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([
            ['title' => 'Comma', 'company' => 'X', 'description' => 'd', 'salary' => '$80,000 - $120,000', 'url' => 'https://example.com/1'],
            ['title' => 'Short', 'company' => 'X', 'description' => 'd', 'salary' => '50k-70k', 'url' => 'https://example.com/2'],
            ['title' => 'Numeric', 'company' => 'X', 'description' => 'd', 'salary_min' => '90000', 'salary_max' => '110000', 'url' => 'https://example.com/3'],
            ['title' => 'Unknown', 'company' => 'X', 'description' => 'd', 'salary' => 'Not disclosed', 'url' => 'https://example.com/4'],
        ]);

        $this->runImport($source)->assertStatus(200);

        $comma = JobListing::where('title', 'Comma')->firstOrFail();
        $this->assertSame(80000, $comma->salary_min);
        $this->assertSame(120000, $comma->salary_max);

        $short = JobListing::where('title', 'Short')->firstOrFail();
        $this->assertSame(50000, $short->salary_min);
        $this->assertSame(70000, $short->salary_max);

        $numeric = JobListing::where('title', 'Numeric')->firstOrFail();
        $this->assertSame(90000, $numeric->salary_min);
        $this->assertSame(110000, $numeric->salary_max);

        $unknown = JobListing::where('title', 'Unknown')->firstOrFail();
        $this->assertNull($unknown->salary_min);
        $this->assertNull($unknown->salary_max);
    }

    public function test_remote_classification_uses_explicit_or_text_evidence(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([
            ['title' => 'Explicit Onsite', 'company' => 'X', 'description' => 'Normal role.', 'remote_type' => 'on-site', 'url' => 'https://example.com/1'],
            ['title' => 'Explicit Remote', 'company' => 'X', 'description' => 'Normal role.', 'remote_type' => 'Remote', 'url' => 'https://example.com/2'],
            ['title' => 'Hybrid Product Manager', 'company' => 'X', 'description' => 'Join our team.', 'url' => 'https://example.com/3'],
            ['title' => 'Backend Engineer', 'company' => 'X', 'description' => 'This role is fully remote.', 'url' => 'https://example.com/4'],
            ['title' => 'Office Coordinator', 'company' => 'X', 'description' => 'Join our team in Berlin.', 'url' => 'https://example.com/5'],
        ]);

        $this->runImport($source)->assertStatus(200);

        $this->assertSame('on_site', JobListing::where('title', 'Explicit Onsite')->value('remote_type'));
        $this->assertSame('remote', JobListing::where('title', 'Explicit Remote')->value('remote_type'));
        $this->assertSame('hybrid', JobListing::where('title', 'Hybrid Product Manager')->value('remote_type'));
        $this->assertSame('remote', JobListing::where('title', 'Backend Engineer')->value('remote_type'));
        $this->assertNull(JobListing::where('title', 'Office Coordinator')->value('remote_type'));
    }

    public function test_data_quality_indicators_flag_incomplete_records(): void
    {
        $partial = JobListing::create([
            'company_name' => 'ACME',
            'title' => 'Engineer',
            'description' => 'Build things.',
        ]);

        $this->assertSame('partial', $partial->data_quality);
        $this->assertContains('missing_location', $partial->quality_issues);
        $this->assertContains('missing_employment_type', $partial->quality_issues);

        $incomplete = JobListing::create([
            'company_name' => 'ACME',
            'title' => 'Engineer',
            'description' => '',
        ]);

        $this->assertSame('incomplete', $incomplete->data_quality);
        $this->assertContains('missing_description', $incomplete->quality_issues);
        $this->assertContains('missing_location', $incomplete->quality_issues);
        $this->assertContains('missing_employment_type', $incomplete->quality_issues);

        $complete = JobListing::create([
            'company_name' => 'ACME',
            'title' => 'Engineer',
            'description' => 'Build things.',
            'location' => 'Berlin',
            'employment_type' => 'full-time',
        ]);

        $this->assertSame('complete', $complete->data_quality);
        $this->assertNull($complete->quality_issues);
    }

    public function test_dedup_hash_is_stable_for_equivalent_values(): void
    {
        $first = JobListing::create([
            'company_name' => 'Acme Corp',
            'title' => 'Backend Engineer',
            'description' => 'Build APIs.',
            'location' => 'Berlin',
        ]);

        $second = JobListing::create([
            'company_name' => '  acme   corp ',
            'title' => ' BACKEND  ENGINEER ',
            'description' => 'Build APIs.',
            'location' => ' Berlin ',
        ]);

        $this->assertSame($first->dedup_hash, $second->dedup_hash);
        $this->assertSame(
            JobListing::dedupHashFor('Acme Corp', 'Backend Engineer', 'Berlin'),
            $first->dedup_hash,
        );
    }

    public function test_duplicate_fallback_updates_existing_job_and_preserves_provenance(): void
    {
        $this->login($this->makeAdmin());

        $sourceA = $this->makeSource(['name' => 'Source A']);
        $sourceB = $this->makeSource(['name' => 'Source B']);

        $items = [[
            'id' => 'a-1',
            'title' => 'Backend Engineer',
            'company' => 'ACME',
            'location' => 'Berlin',
            'description' => 'First version.',
            'url' => 'https://example.com/a/1',
        ]];

        // A mutable fake lets each import see a different payload without
        // registering competing stub callbacks.
        Http::fake([
            'example.com/*' => function () use (&$items) {
                return Http::response(['jobs' => $items], 200);
            },
        ]);

        $this->runImport($sourceA)->assertStatus(200)->assertJsonPath('import.imported_count', 1);

        // Same normalized company/title/location from another source with a
        // different URL and external ID should update, not duplicate.
        $items = [[
            'id' => 'b-1',
            'title' => 'Backend Engineer',
            'company' => 'ACME',
            'location' => 'Berlin',
            'description' => 'Second version.',
            'url' => 'https://example.com/b/1',
        ]];

        $this->runImport($sourceB)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1);

        $this->assertSame(1, JobListing::count());

        $job = JobListing::firstOrFail();
        $this->assertSame('Second version.', $job->description);
        $this->assertSame($sourceA->id, $job->job_source_id);
        $this->assertSame('a-1', $job->external_id);
        $this->assertSame('https://example.com/a/1', $job->source_url);

        // A different company with the same title must create a new listing.
        $items = [[
            'id' => 'b-2',
            'title' => 'Backend Engineer',
            'company' => 'Other Corp',
            'location' => 'Berlin',
            'description' => 'Unrelated role.',
            'url' => 'https://example.com/b/2',
        ]];

        $this->runImport($sourceB)->assertStatus(200)->assertJsonPath('import.imported_count', 1);
        $this->assertSame(2, JobListing::count());
    }

    public function test_same_source_update_counts_as_duplicate(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $item = [
            'id' => 'job-1',
            'title' => 'Frontend Developer',
            'company' => 'ACME',
            'description' => 'First.',
            'url' => 'https://example.com/job-1',
        ];
        $items = [$item];

        Http::fake([
            'example.com/*' => function () use (&$items) {
                return Http::response(['jobs' => $items], 200);
            },
        ]);

        $this->runImport($source)->assertStatus(200);

        $items = [array_merge($item, ['description' => 'Updated.'])];
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1);

        $this->assertSame(1, JobListing::count());
        $this->assertSame('Updated.', JobListing::firstOrFail()->description);
    }

    public function test_sponsorship_evidence_is_preserved_and_not_inferred(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([
            [
                'title' => 'Sponsored Role',
                'company' => 'X',
                'description' => 'We sponsor visas.',
                'sponsorship_status' => 'supported',
                'sponsorship_evidence' => 'https://example.com/jobs/1#visa',
                'url' => 'https://example.com/1',
            ],
            [
                'title' => 'Unavailable Role',
                'company' => 'Y',
                'description' => 'No visa support.',
                'sponsorship_status' => 'unavailable',
                'sponsorship_evidence' => 'Job description states no visa sponsorship.',
                'url' => 'https://example.com/2',
            ],
            [
                'title' => 'Unknown Role',
                'company' => 'Z',
                'description' => 'No statement provided.',
                'url' => 'https://example.com/3',
            ],
        ]);

        $this->runImport($source)->assertStatus(200);

        $sponsored = JobListing::where('title', 'Sponsored Role')->firstOrFail();
        $this->assertSame('supported', $sponsored->sponsorship_status);
        $this->assertSame('https://example.com/jobs/1#visa', $sponsored->sponsorship_evidence);

        $unavailable = JobListing::where('title', 'Unavailable Role')->firstOrFail();
        $this->assertSame('unavailable', $unavailable->sponsorship_status);
        $this->assertSame('Job description states no visa sponsorship.', $unavailable->sponsorship_evidence);

        $unknown = JobListing::where('title', 'Unknown Role')->firstOrFail();
        $this->assertSame('unknown', $unknown->sponsorship_status);
        $this->assertNull($unknown->sponsorship_evidence);
    }

    public function test_source_health_transitions_and_recovers_after_success(): void
    {
        $this->login($this->makeAdmin());

        $source = JobSource::create([
            'name' => 'Failing Source',
            'type' => 'rss',
            'enabled' => true,
            'config' => ['feed_url' => 'https://example.com/feed.xml'],
        ]);

        $response = Http::response('server error', 500);
        Http::fake([
            'example.com/*' => function () use (&$response) {
                return $response;
            },
        ]);

        foreach ([1, 2, 3] as $attempt) {
            $this->runImport($source)->assertStatus(200)->assertJsonPath('import.status', 'failed');

            $source->refresh();
            $this->assertSame($attempt, $source->consecutive_failures);
            $this->assertSame($attempt >= 3 ? 'unhealthy' : 'degraded', $source->health_status);
            $this->assertNull($source->last_success_at);
        }

        $failedImport = $source->imports()->latest('id')->firstOrFail();
        $this->assertSame(1, $failedImport->error_count);
        $this->assertSame(1, $failedImport->error_categories['http']);

        // A successful run recovers the source and records the success time.
        $response = Http::response(
            '<?xml version="1.0"?><rss version="2.0"><channel><title>Feed</title></channel></rss>',
            200,
        );

        $this->runImport($source)->assertStatus(200)->assertJsonPath('import.status', 'completed');

        $source->refresh();
        $this->assertSame(0, $source->consecutive_failures);
        $this->assertSame('healthy', $source->health_status);
        $this->assertNotNull($source->last_success_at);
        $this->assertNull($source->error_summary);
    }

    public function test_import_diagnostics_count_validation_and_duplicates(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource();

        $this->fakeJobs([
            [
                'id' => 'valid-1',
                'title' => 'Valid Job',
                'company' => 'ACME',
                'description' => 'Valid description.',
                'url' => 'https://example.com/valid',
            ],
            [
                'id' => 'invalid-1',
                'title' => 'Invalid Job',
                'company' => 'ACME',
                'description' => '',
                'url' => 'https://example.com/invalid',
            ],
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'completed_with_errors')
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.skipped_count', 1)
            ->assertJsonPath('import.validation_failed_count', 1)
            ->assertJsonPath('import.duplicate_count', 0);

        $first = $source->imports()->latest('id')->firstOrFail();
        $this->assertNotNull($first->duration_ms);
        $this->assertSame(['validation' => 1], $first->error_categories);

        // Re-running the same feed updates the valid row and skips the invalid
        // one; diagnostics must be stable rather than creating duplicates.
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1)
            ->assertJsonPath('import.validation_failed_count', 1);

        $this->assertSame(1, JobListing::count());

        $history = $this->getJson("/api/v1/job-sources/{$source->id}/import-history", self::SPA_HEADERS)
            ->assertStatus(200)
            ->assertJsonPath('imports.0.duplicate_count', 1)
            ->assertJsonPath('imports.0.validation_failed_count', 1);

        $this->assertNotNull($history->json('imports.0.duration_ms'));

        $source->refresh();
        $this->assertSame('completed_with_errors', $source->last_import_status);
        $this->assertNotNull($source->last_success_at);
    }

    public function test_source_endpoints_forbid_non_admin(): void
    {
        $user = User::factory()->create();
        $this->login($user);

        $source = JobSource::create([
            'name' => 'S',
            'type' => 'rss',
            'enabled' => true,
        ]);

        $this->getJson("/api/v1/job-sources/{$source->id}/import-history", self::SPA_HEADERS)
            ->assertStatus(403);
        $this->getJson('/api/v1/job-imports', self::SPA_HEADERS)->assertStatus(403);
    }

    public function test_source_endpoints_allow_admin(): void
    {
        $this->login($this->makeAdmin());

        $source = JobSource::create([
            'name' => 'S',
            'type' => 'rss',
            'enabled' => true,
        ]);

        $this->getJson("/api/v1/job-sources/{$source->id}/import-history", self::SPA_HEADERS)
            ->assertStatus(200);
        $this->getJson('/api/v1/job-imports', self::SPA_HEADERS)->assertStatus(200);
    }

    public function test_source_index_does_not_expose_configuration(): void
    {
        $this->login($this->makeAdmin());

        JobSource::create([
            'name' => 'Secret Source',
            'type' => 'json_api',
            'enabled' => true,
            'config' => [
                'endpoint' => 'https://example.com/api/jobs',
                'api_key' => 'super-secret-token',
            ],
        ]);

        $response = $this->getJson('/api/v1/job-sources', self::SPA_HEADERS)->assertStatus(200);

        $response->assertJsonMissingPath('sources.0.config');
        $this->assertStringNotContainsString('super-secret-token', $response->getContent());
    }
}
