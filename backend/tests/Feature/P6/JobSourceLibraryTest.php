<?php

namespace Tests\Feature\P6;

use App\Models\JobImport;
use App\Models\JobSource;
use App\Models\SourceDiscoveryResult;
use App\Models\User;
use App\Services\SourceIntegrationManager;
use App\Services\SourceValidationService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class JobSourceLibraryTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        $this->app->instance(SourceValidationService::class,
            new SourceValidationService(fn (string $host) => '93.184.216.34'));
    }

    public function test_manual_source_is_user_scoped_and_pending_review(): void
    {
        $user = User::factory()->create();
        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/', [
            'website_url' => 'https://example.com/jobs?utm_source=x',
            'website_name' => 'Example Jobs',
        ]);
        $response->assertStatus(201);
        $this->assertSame('https://example.com/jobs', $response->json('data.canonical_url'));
        $this->assertSame('PENDING_REVIEW', $response->json('data.lifecycle_status'));

        $other = User::factory()->create();
        $source = JobSource::first();
        $this->actingAs($other)->getJson('/api/v1/job-source-library/' . $source->id)->assertStatus(404);
    }

    public function test_ssrf_targets_are_blocked(): void
    {
        $service = app(SourceValidationService::class);
        foreach (['http://127.0.0.1', 'http://10.0.0.5', 'http://192.168.1.4',
            'http://169.254.169.254/latest/meta-data', 'file:///etc/passwd', 'ftp://example.com'] as $url) {
            $this->assertFalse($service->validate($url)['ok'], $url);
        }
    }

    public function test_csv_import_preview_sanitizes_formulas_and_flags_duplicates(): void
    {
        $user = User::factory()->create();
        $csv = "Website Name,Website URL,Category,Notes\n"
            . "First,https://one.example.com/jobs,Aggregator,=CMD|'calc'\n"
            . "Dup,https://one.example.com/jobs,Aggregator,note\n"
            . "Bad,not-a-url,Aggregator,note\n";
        $file = UploadedFile::fake()->createWithContent('sources.csv', $csv);

        $preview = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/preview', [
            'file' => $file,
        ]);
        $preview->assertStatus(200);
        $this->assertSame(1, $preview->json('counts.valid'));
        $this->assertSame(1, $preview->json('counts.duplicates'));
        $this->assertSame(1, $preview->json('counts.invalid'));
        $this->assertStringStartsWith("'", $preview->json('valid.0.normalized.user_notes'));

        $confirm = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/confirm', [
            'rows' => $preview->json('valid'), 'confirm' => 'IMPORT',
        ]);
        $confirm->assertStatus(200);
        $this->assertSame(1, JobSource::where('user_id', $user->id)->where('name', 'First')->count());
        $this->assertSame('PENDING_REVIEW', JobSource::where('user_id', $user->id)->where('name', 'First')->first()->lifecycle_status);
    }

    public function test_discovery_requires_evidence_and_never_auto_integrates(): void
    {
        $user = User::factory()->create();
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-discovery-');
        file_put_contents($path, json_encode(['results' => [
            ['name' => 'Remote Jobs', 'url' => 'https://remote.example.com/jobs',
                'description' => 'Remote roles', 'rank' => 1, 'evidence_urls' => ['https://search.example.com/q']],
            ['name' => 'No Evidence', 'url' => 'https://noevidence.example.com', 'evidence_urls' => []],
        ]]));
        config(['sources.search_provider' => 'local-fixture', 'sources.fixture_path' => $path]);

        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/discover', [
            'query' => 'Find remote job portals',
        ]);
        $response->assertStatus(200);
        $this->assertSame(1, $response->json('count'));
        $result = SourceDiscoveryResult::first();
        $this->assertSame('UNVERIFIED', $result->verification_status);
        $this->assertSame('PENDING', $result->decision);
        $this->assertSame(0, JobSource::count());

        $this->actingAs($user)->postJson('/api/v1/job-source-library/discoveries/' . $result->id . '/decision', [
            'decision' => 'APPROVED',
        ])->assertStatus(200);
        $this->assertSame('APPROVED', $result->fresh()->decision);
    }

    public function test_state_machine_rejects_invalid_transition_and_missing_gate(): void
    {
        $user = User::factory()->create();
        $source = JobSource::create(['user_id' => $user->id, 'name' => 'S',
            'canonical_url' => 'https://s.example.com', 'lifecycle_status' => 'PENDING_REVIEW']);
        $manager = app(SourceIntegrationManager::class);

        try {
            $manager->transition($source, 'CONNECTED');
            $this->fail('Expected invalid transition.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('Invalid source transition', $e->getMessage());
        }

        $source->update(['lifecycle_status' => 'INTEGRATION_READY']);
        try {
            $manager->transition($source, 'CONNECTED', []);
            $this->fail('Expected connection gate failure.');
        } catch (\RuntimeException $e) {
            $this->assertStringContainsString('Connection gate', $e->getMessage());
        }
        $this->assertSame('INTEGRATION_READY', $source->fresh()->lifecycle_status);
    }

    public function test_robots_disallow_blocks_validation(): void
    {
        Http::fake([
            '*' => Http::sequence()
                ->push('<html><title>Jobs</title></html>', 200)
                ->push("User-agent: *\nDisallow: /\n", 200),
        ]);
        $result = app(SourceValidationService::class)->validate('https://example.com/jobs');
        $this->assertFalse($result['ok']);
        $this->assertSame('robots_disallowed', $result['reason']);
    }

    public function test_template_and_report_downloads_are_sanitized(): void
    {
        $user = User::factory()->create();
        $csv = $this->actingAs($user)->get('/api/v1/job-source-library/template/csv');
        $csv->assertStatus(200);
        $this->assertStringContainsString('Website Name,Website URL', $csv->streamedContent());

        $xlsx = $this->actingAs($user)->get('/api/v1/job-source-library/template/xlsx');
        $xlsx->assertStatus(200);
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-test-');
        file_put_contents($path, $xlsx->streamedContent());
        $zip = new \ZipArchive();
        $this->assertTrue($zip->open($path) === true);
        $this->assertStringContainsString('Website Name', (string) $zip->getFromName('xl/sharedStrings.xml'));
        $zip->close();
        @unlink($path);

        $report = $this->actingAs($user)->post('/api/v1/job-source-library/import/report', [
            'format' => 'csv',
            'preview' => ['invalid' => [[
                'row' => 3, 'reason' => 'invalid_url',
                'normalized' => ['name' => '=CMD|calc', 'canonical_url' => ''],
            ]]],
        ]);
        $report->assertStatus(200);
        $this->assertStringContainsString("'=CMD|calc", $report->streamedContent());
    }

    public function test_rss_health_check_runs_bounded_dry_run(): void
    {
        $user = User::factory()->create();
        $source = JobSource::create(['user_id' => $user->id, 'name' => 'Feed',
            'canonical_url' => 'https://feed.example.com', 'integration_method' => 'RSS_XML']);
        $rss = '<?xml version="1.0"?><rss version="2.0"><channel><title>Jobs</title>'
            . '<item><title>Developer</title><link>https://feed.example.com/job/1</link>'
            . '<description>Role</description></item></channel></rss>';

        Http::fake([
            '*' => Http::sequence()
                ->push('<html><title>Jobs</title></html>', 200)
                ->push("User-agent: *\nAllow: /\n", 200)
                ->push($rss, 200),
        ]);

        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/' . $source->id . '/test', [
            'integration_method' => 'RSS_XML',
            'spec' => ['feed_url' => 'https://feed.example.com'],
        ]);
        $response->assertStatus(200);
        $this->assertSame(1, $response->json('sample_count'));
        $this->assertTrue($response->json('normalization_ok'));
    }
}
