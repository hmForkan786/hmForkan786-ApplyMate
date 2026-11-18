<?php

namespace Tests\Feature\JobImport;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use App\Services\JobImport\Adapters\AshbyAdapter;
use App\Services\JobImport\Adapters\WorkableAdapter;
use App\Services\JobImport\JobSourceAdapterFactory;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Public job board integration coverage for Ashby and Workable.
 *
 * Both adapters read credential-free, publicly documented endpoints on fixed
 * hosts (SSRF-safe). All external HTTP is mocked; the existing import pipeline
 * provides normalization, deduplication, quality, health, and diagnostics.
 */
class AshbyWorkableJobBoardsTest extends TestCase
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

    private function makeSource(string $type, array $config, array $overrides = []): JobSource
    {
        return JobSource::create(array_merge([
            'name' => $type === 'ashby' ? 'ACME Ashby' : 'ACME Workable',
            'type' => $type,
            'enabled' => true,
            'config' => $config,
        ], $overrides));
    }

    private function runImport(JobSource $source): \Illuminate\Testing\TestResponse
    {
        return $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
    }

    public function test_adapter_factory_registers_ashby_and_workable(): void
    {
        $this->assertInstanceOf(AshbyAdapter::class, JobSourceAdapterFactory::for('ashby'));
        $this->assertInstanceOf(WorkableAdapter::class, JobSourceAdapterFactory::for('workable'));
    }

    public function test_ashby_parsing_normalization_and_provenance(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('ashby', ['board_name' => 'acme']);

        Http::fake([
            'api.ashbyhq.com/*' => Http::response([
                'jobs' => [
                    [
                        'id' => 'job-123',
                        'title' => 'Senior Backend Engineer',
                        'location' => 'Berlin, Germany',
                        'employmentType' => 'FullTime',
                        'workplaceType' => 'Remote',
                        'isListed' => true,
                        'publishedAt' => '2025-05-01T10:00:00Z',
                        'jobUrl' => 'https://jobs.ashbyhq.com/acme/job-123',
                        'applyUrl' => 'https://jobs.ashbyhq.com/acme/job-123/application',
                        'address' => ['postalAddress' => ['addressCountry' => 'Germany', 'addressLocality' => 'Berlin']],
                        'descriptionPlain' => "Build APIs.\nWork with the team.",
                    ],
                    [
                        // Unlisted postings must not be imported as public listings.
                        'id' => 'hidden-1',
                        'title' => 'Hidden Role',
                        'isListed' => false,
                        'jobUrl' => 'https://jobs.ashbyhq.com/acme/hidden-1',
                        'descriptionPlain' => 'Should not appear.',
                    ],
                ],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'completed')
            ->assertJsonPath('import.imported_count', 1);

        $job = JobListing::firstOrFail();
        $this->assertSame('Senior Backend Engineer', $job->title);
        $this->assertSame('ACME Ashby', $job->company_name);
        $this->assertSame('Berlin, Germany', $job->location);
        $this->assertSame('Germany', $job->country);
        $this->assertSame('Build APIs. Work with the team.', $job->description);
        $this->assertSame('https://jobs.ashbyhq.com/acme/job-123', $job->source_url);
        $this->assertSame('job-123', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
        $this->assertSame('full-time', $job->employment_type);
        $this->assertSame('remote', $job->remote_type);
        $this->assertSame(date('Y-m-d H:i:s', strtotime('2025-05-01T10:00:00Z')), $job->posted_at->toDateTimeString());
    }

    public function test_ashby_html_fallback_and_missing_fields_are_handled(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('ashby', ['board_name' => 'acme']);

        Http::fake([
            'api.ashbyhq.com/*' => Http::response([
                'jobs' => [
                    [
                        'id' => 'job-html',
                        'title' => 'Designer',
                        'isListed' => true,
                        'jobUrl' => 'https://jobs.ashbyhq.com/acme/job-html',
                        'descriptionHtml' => '<p>Design <strong>great</strong> products.</p>',
                        'isRemote' => true,
                    ],
                    [
                        // Missing required description/title handled as validation skip.
                        'id' => 'bad-1',
                        'title' => 'No Description',
                        'isListed' => true,
                        'jobUrl' => 'https://jobs.ashbyhq.com/acme/bad-1',
                    ],
                ],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.skipped_count', 1)
            ->assertJsonPath('import.validation_failed_count', 1);

        $job = JobListing::firstOrFail();
        $this->assertSame('Design great products.', $job->description);
        $this->assertSame('remote', $job->remote_type);
        $this->assertNull($job->location);
    }

    public function test_ashby_failures_and_malformed_responses_are_classified(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('ashby', ['board_name' => 'acme']);

        $response = Http::response([], 500);
        Http::fake([
            'api.ashbyhq.com/*' => function () use (&$response) {
                return $response;
            },
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.http', 1);

        $response = Http::response('not json', 200);
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.parse', 1);

        $response = Http::response([], 429);
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.rate_limit', 1);

        $source->refresh();
        $this->assertSame(3, $source->consecutive_failures);
        $this->assertSame('unhealthy', $source->health_status);
    }

    public function test_ashby_duplicate_reimport_updates_existing_listing(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('ashby', ['board_name' => 'acme']);

        $items = [[
            'id' => 'job-55',
            'title' => 'Platform Engineer',
            'isListed' => true,
            'jobUrl' => 'https://jobs.ashbyhq.com/acme/job-55',
            'location' => 'Hamburg',
            'descriptionPlain' => 'First version.',
            'publishedAt' => '2025-05-01T10:00:00Z',
        ]];

        Http::fake([
            'api.ashbyhq.com/*' => function () use (&$items) {
                return Http::response(['jobs' => $items], 200);
            },
        ]);

        $this->runImport($source)->assertStatus(200);

        $items[0]['descriptionPlain'] = 'Second version.';

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1);

        $this->assertSame(1, JobListing::count());
        $job = JobListing::firstOrFail();
        $this->assertSame('Second version.', $job->description);
        $this->assertSame('job-55', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
    }

    public function test_ashby_uses_fixed_public_host_and_ignores_private_base_url(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('ashby', ['board_name' => 'acme'], [
            'base_url' => 'http://127.0.0.1/private-feed',
        ]);

        Http::fake([
            'api.ashbyhq.com/*' => Http::response([
                'jobs' => [[
                    'id' => 'job-9',
                    'title' => 'Fixed Host Role',
                    'isListed' => true,
                    'jobUrl' => 'https://jobs.ashbyhq.com/acme/job-9',
                    'descriptionPlain' => 'Uses the official API host.',
                ]],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1);

        Http::assertSent(fn ($request) => str_starts_with($request->url(), 'https://api.ashbyhq.com/posting-api/job-board/acme'));
    }

    public function test_workable_parsing_normalization_and_provenance(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('workable', ['subdomain' => 'acme']);

        Http::fake([
            'apply.workable.com/*' => Http::response([
                'name' => 'ACME Inc',
                'jobs' => [
                    [
                        'title' => 'Frontend Engineer',
                        'shortcode' => 'ABC123',
                        'employment_type' => 'full_time',
                        'telecommuting' => true,
                        'department' => 'Engineering',
                        'url' => 'https://apply.workable.com/acme/j/ABC123/',
                        'shortlink' => 'https://apply.workable.com/j/ABC123',
                        'location' => ['country' => 'Germany', 'city' => 'Berlin', 'region' => 'Berlin'],
                        'created_at' => '2025-04-01T09:00:00Z',
                        'published_on' => '2025-04-02',
                        'description' => '<p>Build <strong>UI</strong>.</p>',
                    ],
                ],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'completed')
            ->assertJsonPath('import.imported_count', 1);

        $job = JobListing::firstOrFail();
        $this->assertSame('Frontend Engineer', $job->title);
        $this->assertSame('ACME Workable', $job->company_name);
        $this->assertSame('Berlin, Berlin, Germany', $job->location);
        $this->assertSame('Germany', $job->country);
        $this->assertSame('Build UI.', $job->description);
        $this->assertSame('https://apply.workable.com/acme/j/ABC123/', $job->source_url);
        $this->assertSame('ABC123', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
        $this->assertSame('full-time', $job->employment_type);
        $this->assertSame('remote', $job->remote_type);
        $this->assertSame('2025-04-02', $job->posted_at->toDateString());
    }

    public function test_workable_missing_and_invalid_fields_are_reported(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('workable', ['subdomain' => 'acme']);

        Http::fake([
            'apply.workable.com/*' => Http::response([
                'jobs' => [
                    [
                        // Missing title/description -> validation skip.
                        'shortcode' => 'NOPE1',
                        'url' => 'https://apply.workable.com/acme/j/NOPE1/',
                    ],
                    [
                        'title' => 'Valid Role',
                        'shortcode' => 'OK1',
                        'url' => 'https://apply.workable.com/acme/j/OK1/',
                        'description' => '<p>Valid description.</p>',
                    ],
                ],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.skipped_count', 1)
            ->assertJsonPath('import.validation_failed_count', 1);

        $this->assertSame(1, JobListing::count());
    }

    public function test_workable_failures_rate_limit_and_malformed_responses_are_classified(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('workable', ['subdomain' => 'acme']);

        $response = Http::response([], 500);
        Http::fake([
            'apply.workable.com/*' => function () use (&$response) {
                return $response;
            },
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.http', 1);

        $response = Http::response('not json', 200);
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.parse', 1);

        $response = Http::response([], 429);
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.rate_limit', 1);
    }

    public function test_workable_duplicate_reimport_updates_existing_listing(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('workable', ['subdomain' => 'acme']);

        $jobs = [[
            'title' => 'Data Engineer',
            'shortcode' => 'DE1',
            'url' => 'https://apply.workable.com/acme/j/DE1/',
            'location' => ['country' => 'Germany', 'city' => 'Hamburg', 'region' => ''],
            'description' => '<p>First version.</p>',
            'published_on' => '2025-05-01',
        ]];

        Http::fake([
            'apply.workable.com/*' => function () use (&$jobs) {
                return Http::response(['jobs' => $jobs], 200);
            },
        ]);

        $this->runImport($source)->assertStatus(200);

        $jobs[0]['description'] = '<p>Second version.</p>';

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1);

        $this->assertSame(1, JobListing::count());
        $this->assertSame('Second version.', JobListing::firstOrFail()->description);
        $this->assertSame('DE1', JobListing::firstOrFail()->external_id);
    }

    public function test_workable_uses_fixed_public_host_and_ignores_private_base_url(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('workable', ['subdomain' => 'acme'], [
            'base_url' => 'http://127.0.0.1/private-feed',
        ]);

        Http::fake([
            'apply.workable.com/*' => Http::response([
                'jobs' => [[
                    'title' => 'Fixed Host Role',
                    'shortcode' => 'FX1',
                    'url' => 'https://apply.workable.com/acme/j/FX1/',
                    'description' => '<p>Uses the official widget host.</p>',
                ]],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1);

        Http::assertSent(fn ($request) => str_starts_with($request->url(), 'https://apply.workable.com/api/v1/widget/accounts/acme'));
    }

    public function test_source_config_for_ashby_and_workable_is_validated_and_sanitized(): void
    {
        $this->login($this->makeAdmin());

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Missing Board',
            'type' => 'ashby',
        ], self::SPA_HEADERS)->assertStatus(422);

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Invalid Board',
            'type' => 'ashby',
            'config' => ['board_name' => 'bad board!@#'],
        ], self::SPA_HEADERS)->assertStatus(422);

        $response = $this->postJson('/api/v1/job-sources', [
            'name' => 'Acme Ashby',
            'type' => 'ashby',
            'config' => [
                'board_name' => 'acme-board',
                'api_key' => 'super-secret-token',
            ],
        ], self::SPA_HEADERS)->assertStatus(201);

        $source = JobSource::where('name', 'Acme Ashby')->firstOrFail();
        $this->assertSame(['board_name' => 'acme-board'], $source->config);
        $this->assertStringNotContainsString('super-secret-token', $response->getContent());

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Missing Subdomain',
            'type' => 'workable',
        ], self::SPA_HEADERS)->assertStatus(422);

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Acme Workable',
            'type' => 'workable',
            'config' => ['subdomain' => 'acme-co'],
        ], self::SPA_HEADERS)->assertStatus(201);

        $this->assertDatabaseHas('job_sources', [
            'name' => 'Acme Workable',
            'type' => 'workable',
        ]);
    }
}
