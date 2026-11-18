<?php

namespace Tests\Feature\JobImport;

use App\Models\JobListing;
use App\Models\JobSource;
use App\Models\User;
use App\Services\JobImport\Adapters\GreenhouseAdapter;
use App\Services\JobImport\Adapters\LeverAdapter;
use App\Services\JobImport\JobSourceAdapterFactory;
use App\Services\JobImport\UrlSafety;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

/**
 * Official public job board integration coverage (Greenhouse + Lever).
 *
 * All external HTTP is faked; the adapters are exercised through the existing
 * import pipeline so normalization, deduplication, quality, health, and
 * diagnostics behavior stays covered by the same code path.
 */
class OfficialJobBoardsTest extends TestCase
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
            'name' => $type === 'greenhouse' ? 'ACME Greenhouse' : 'ACME Lever',
            'type' => $type,
            'enabled' => true,
            'config' => $config,
        ], $overrides));
    }

    private function runImport(JobSource $source): \Illuminate\Testing\TestResponse
    {
        return $this->postJson("/api/v1/job-sources/{$source->id}/import", [], self::SPA_HEADERS);
    }

    /**
     * @return array{jobs:list<array<string,mixed>>,meta:array{total:int}}
     */
    private function greenhousePage(int $startId, int $count): array
    {
        $jobs = [];

        for ($i = $startId; $i < $startId + $count; $i++) {
            $jobs[] = [
                'id' => $i,
                'title' => 'Greenhouse Role ' . $i,
                'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/' . $i,
                'location' => ['name' => 'Berlin'],
                'content' => '<p>Description for role ' . $i . '.</p>',
                'updated_at' => '2025-05-01T10:00:00Z',
                'metadata' => [
                    ['id' => 1, 'name' => 'Employment Type', 'value_type' => 'text', 'value' => 'Full-time'],
                ],
            ];
        }

        return ['jobs' => $jobs, 'meta' => ['total' => $startId + $count + 100]];
    }

    /**
     * @return list<array<string,mixed>>
     */
    private function leverPage(int $startId, int $count): array
    {
        $jobs = [];

        for ($i = $startId; $i < $startId + $count; $i++) {
            $jobs[] = [
                'id' => 'lever-' . $i,
                'text' => 'Lever Role ' . $i,
                'hostedUrl' => 'https://jobs.lever.co/acme/lever-' . $i,
                'categories' => ['location' => 'Berlin', 'commitment' => 'Fulltime'],
                'country' => 'DE',
                'workplaceType' => 'hybrid',
                'descriptionPlain' => 'Description for role ' . $i . '.',
                'createdAt' => 1746086400000,
            ];
        }

        return $jobs;
    }

    public function test_adapter_factory_registers_official_board_adapters(): void
    {
        $this->assertInstanceOf(GreenhouseAdapter::class, JobSourceAdapterFactory::for('greenhouse'));
        $this->assertInstanceOf(LeverAdapter::class, JobSourceAdapterFactory::for('lever'));
    }

    public function test_greenhouse_parsing_normalization_and_provenance(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        Http::fake([
            'boards-api.greenhouse.io/*' => Http::response([
                'jobs' => [
                    [
                        'id' => 12345,
                        'title' => 'Senior Backend Engineer',
                        'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/12345',
                        'location' => ['name' => 'Berlin, Germany'],
                        'updated_at' => '2025-05-01T10:00:00Z',
                        'application_deadline' => '2026-06-01T00:00:00Z',
                        // Boards sometimes double-encode HTML entities inside JSON.
                        'content' => 'This is the job description. &amp;lt;p&amp;gt;Any HTML included through the editor.&amp;lt;/p&amp;gt;',
                        'metadata' => [
                            ['id' => 1, 'name' => 'Employment Type', 'value_type' => 'text', 'value' => 'Full Time'],
                            ['id' => 2, 'name' => 'Workplace', 'value_type' => 'text', 'value' => 'Remote'],
                        ],
                    ],
                ],
                'meta' => ['total' => 1],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'completed')
            ->assertJsonPath('import.imported_count', 1);

        $job = JobListing::firstOrFail();
        $this->assertSame('Senior Backend Engineer', $job->title);
        $this->assertSame('ACME Greenhouse', $job->company_name);
        $this->assertSame('Berlin, Germany', $job->location);
        $this->assertSame('This is the job description. Any HTML included through the editor.', $job->description);
        $this->assertSame('https://boards.greenhouse.io/acme/jobs/12345', $job->source_url);
        $this->assertSame('12345', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
        $this->assertSame('full-time', $job->employment_type);
        $this->assertSame('remote', $job->remote_type);
        $this->assertSame(date('Y-m-d H:i:s', strtotime('2025-05-01T10:00:00Z')), $job->posted_at->toDateTimeString());
        $this->assertSame('2026-06-01', $job->application_deadline->toDateString());
        $this->assertSame('complete', $job->data_quality);
    }

    public function test_greenhouse_pagination_is_followed(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        Http::fake([
            'boards-api.greenhouse.io/*' => Http::sequence()
                ->push($this->greenhousePage(1, 100), 200)
                ->push($this->greenhousePage(101, 2), 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 102)
            ->assertJsonPath('import.duplicate_count', 0);

        $this->assertSame(102, JobListing::count());
    }

    public function test_greenhouse_malformed_response_fails_with_parse_category(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        Http::fake([
            'boards-api.greenhouse.io/*' => Http::response('not json', 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.parse', 1);

        $import = $source->imports()->latest('id')->firstOrFail();
        $this->assertStringContainsString('Malformed', implode(' ', $import->errors ?? []));
    }

    public function test_greenhouse_http_failure_and_rate_limit_are_classified(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        $response = Http::response([], 500);
        Http::fake([
            'boards-api.greenhouse.io/*' => function () use (&$response) {
                return $response;
            },
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.http', 1);

        $response = Http::response([], 429);
        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.status', 'failed')
            ->assertJsonPath('import.error_categories.rate_limit', 1);

        $this->assertDatabaseHas('job_imports', [
            'job_source_id' => $source->id,
            'status' => 'failed',
        ]);
    }

    public function test_greenhouse_skips_invalid_items_and_reports_validation(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        Http::fake([
            'boards-api.greenhouse.io/*' => Http::response([
                'jobs' => [
                    [
                        'id' => 1,
                        'title' => 'Valid Role',
                        'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/1',
                        'content' => 'A valid description.',
                    ],
                    [
                        'id' => 2,
                        'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/2',
                        'content' => 'Missing title.',
                    ],
                    [
                        'id' => 3,
                        'title' => 'Missing Description',
                        'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/3',
                    ],
                ],
                'meta' => ['total' => 3],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.skipped_count', 2)
            ->assertJsonPath('import.validation_failed_count', 2)
            ->assertJsonPath('import.error_categories.validation', 2);

        $this->assertSame(1, JobListing::count());
    }

    public function test_greenhouse_uses_fixed_public_host_and_ignores_private_base_url(): void
    {
        $this->assertFalse(UrlSafety::isSafe('http://127.0.0.1/private-feed'));

        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme'], [
            'base_url' => 'http://127.0.0.1/private-feed',
        ]);

        Http::fake([
            'boards-api.greenhouse.io/*' => Http::response([
                'jobs' => [
                    [
                        'id' => 9,
                        'title' => 'Fixed Host Role',
                        'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/9',
                        'content' => 'Uses the official API host.',
                    ],
                ],
                'meta' => ['total' => 1],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1);

        $this->assertDatabaseHas('job_listings', [
            'external_id' => '9',
            'source_url' => 'https://boards.greenhouse.io/acme/jobs/9',
        ]);
    }

    public function test_lever_parsing_normalization_and_provenance(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('lever', ['company' => 'acme']);

        Http::fake([
            'api.lever.co/*' => Http::response([
                [
                    'id' => 'abc-123',
                    'text' => 'Product Designer',
                    'hostedUrl' => 'https://jobs.lever.co/acme/abc-123',
                    'categories' => [
                        'location' => 'Berlin, Germany',
                        'commitment' => 'Fulltime',
                        'team' => 'Design',
                    ],
                    'country' => 'DE',
                    'workplaceType' => 'hybrid',
                    'descriptionPlain' => 'Design digital products.',
                    'createdAt' => 1746086400000,
                    'salaryRange' => [
                        'currency' => 'EUR',
                        'interval' => 'yearly',
                        'min' => 60000,
                        'max' => 80000,
                    ],
                ],
                [
                    // Missing required description: skipped, not fabricated.
                    'id' => 'no-description',
                    'text' => 'Incomplete Posting',
                    'hostedUrl' => 'https://jobs.lever.co/acme/no-description',
                ],
            ], 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 1)
            ->assertJsonPath('import.skipped_count', 1)
            ->assertJsonPath('import.validation_failed_count', 1);

        $job = JobListing::firstOrFail();
        $this->assertSame('Product Designer', $job->title);
        $this->assertSame('ACME Lever', $job->company_name);
        $this->assertSame('Design digital products.', $job->description);
        $this->assertSame('https://jobs.lever.co/acme/abc-123', $job->source_url);
        $this->assertSame('abc-123', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
        $this->assertSame('Berlin, Germany', $job->location);
        $this->assertSame('DE', $job->country);
        $this->assertSame('full-time', $job->employment_type);
        $this->assertSame('hybrid', $job->remote_type);
        $this->assertSame(60000, $job->salary_min);
        $this->assertSame(80000, $job->salary_max);
        $this->assertSame('EUR', $job->salary_currency);
        $this->assertSame('yearly', $job->salary_period);
        $this->assertSame(date('Y-m-d H:i:s', 1746086400), $job->posted_at->toDateTimeString());
    }

    public function test_lever_pagination_is_followed(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('lever', ['company' => 'acme']);

        Http::fake([
            'api.lever.co/*' => Http::sequence()
                ->push($this->leverPage(1, 100), 200)
                ->push($this->leverPage(101, 1), 200),
        ]);

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 101)
            ->assertJsonPath('import.duplicate_count', 0);

        $this->assertSame(101, JobListing::count());
    }

    public function test_lever_failures_are_classified(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('lever', ['company' => 'acme']);

        $response = Http::response('server error', 500);
        Http::fake([
            'api.lever.co/*' => function () use (&$response) {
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

    public function test_official_board_duplicate_import_updates_existing_listing(): void
    {
        $this->login($this->makeAdmin());
        $source = $this->makeSource('greenhouse', ['board_token' => 'acme']);

        $items = [[
            'id' => 55,
            'title' => 'Platform Engineer',
            'absolute_url' => 'https://boards.greenhouse.io/acme/jobs/55',
            'location' => ['name' => 'Hamburg'],
            'content' => 'First version.',
            'updated_at' => '2025-05-01T10:00:00Z',
        ]];

        Http::fake([
            'boards-api.greenhouse.io/*' => function () use (&$items) {
                return Http::response(['jobs' => $items, 'meta' => ['total' => count($items)]], 200);
            },
        ]);

        $this->runImport($source)->assertStatus(200);

        $items[0]['content'] = 'Second version.';

        $this->runImport($source)
            ->assertStatus(200)
            ->assertJsonPath('import.imported_count', 0)
            ->assertJsonPath('import.updated_count', 1)
            ->assertJsonPath('import.duplicate_count', 1);

        $this->assertSame(1, JobListing::count());
        $job = JobListing::firstOrFail();
        $this->assertSame('Second version.', $job->description);
        $this->assertSame('55', $job->external_id);
        $this->assertSame($source->id, $job->job_source_id);
    }

    public function test_source_config_for_official_boards_is_validated_and_sanitized(): void
    {
        $this->login($this->makeAdmin());

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Missing Board Token',
            'type' => 'greenhouse',
        ], self::SPA_HEADERS)->assertStatus(422);

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Invalid Token',
            'type' => 'greenhouse',
            'config' => ['board_token' => 'bad token!@#'],
        ], self::SPA_HEADERS)->assertStatus(422);

        $response = $this->postJson('/api/v1/job-sources', [
            'name' => 'Acme Board',
            'type' => 'greenhouse',
            'config' => [
                'board_token' => 'acme-board',
                // Unrelated secret must never be persisted or returned.
                'api_key' => 'super-secret-token',
            ],
        ], self::SPA_HEADERS)->assertStatus(201);

        $source = JobSource::where('name', 'Acme Board')->firstOrFail();
        $this->assertSame(['board_token' => 'acme-board'], $source->config);
        $this->assertStringNotContainsString('super-secret-token', $response->getContent());

        $this->postJson('/api/v1/job-sources', [
            'name' => 'Acme Lever',
            'type' => 'lever',
            'config' => ['company' => 'acme-co'],
        ], self::SPA_HEADERS)->assertStatus(201);

        $this->assertDatabaseHas('job_sources', [
            'name' => 'Acme Lever',
            'type' => 'lever',
        ]);
    }
}
