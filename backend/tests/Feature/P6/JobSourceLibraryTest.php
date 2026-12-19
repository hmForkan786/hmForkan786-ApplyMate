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

    public function test_preview_reports_php_upload_limit_failure_as_413(): void
    {
        $user = User::factory()->create();
        // PHP surfaces an upload larger than upload_max_filesize as a failed
        // $_FILES entry (empty tmp_name); Symfony keeps it as an invalid
        // UploadedFile with UPLOAD_ERR_INI_SIZE.
        $response = $this->actingAs($user)->call(
            'POST',
            '/api/v1/job-source-library/import/preview',
            [],
            [],
            ['file' => [
                'name' => 'too-big.csv',
                'type' => 'text/csv',
                'tmp_name' => '',
                'error' => UPLOAD_ERR_INI_SIZE,
                'size' => 0,
            ]],
            ['HTTP_ACCEPT' => 'application/json'],
        );
        $response->assertStatus(413);
        $response->assertJson([
            'message' => 'The file exceeds the server upload limit (maximum 10 MB).',
        ]);
    }

    public function test_csv_import_accepts_excel_utf8_bom_and_semicolon_delimiter(): void
    {
        $user = User::factory()->create();
        $csv = "\xEF\xBB\xBFWebsite Name;Website URL;Category;Country;Notes;Priority\n"
            . "Example Source;https://example.com/jobs;Aggregator;GLOBAL;Note;2\n";
        $file = UploadedFile::fake()->createWithContent('excel-sources.csv', $csv);

        $preview = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/preview', [
            'file' => $file,
        ]);
        $preview->assertStatus(200);
        $this->assertTrue($preview->json('ok'));
        $this->assertSame(['name', 'url', 'category', 'country', 'notes', 'priority'], $preview->json('headers'));
        $this->assertSame(1, $preview->json('counts.valid'));
        $this->assertSame('Example Source', $preview->json('valid.0.normalized.name'));
        $this->assertSame('https://example.com/jobs', $preview->json('valid.0.normalized.canonical_url'));
    }

    public function test_xlsx_import_accepts_template_sheet_name(): void
    {
        $user = User::factory()->create();
        $binary = $this->actingAs($user)->get('/api/v1/job-source-library/template/xlsx')->streamedContent();
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-template-');
        file_put_contents($path, $binary);
        try {
            $file = new UploadedFile($path, 'applymate-sources-template.xlsx', null, null, true);
            $preview = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/preview', [
                'file' => $file,
                'sheet' => 'Sources',
            ]);
            $preview->assertStatus(200);
            $this->assertTrue($preview->json('ok'));
            $this->assertSame(1, $preview->json('counts.valid'));
            $this->assertSame('Example Source', $preview->json('valid.0.normalized.name'));
        } finally {
            @unlink($path);
        }
    }

    public function test_xlsx_import_resolves_named_sheet_and_inline_rich_strings(): void
    {
        $user = User::factory()->create();
        $path = tempnam(sys_get_temp_dir(), 'applymate-p6-inline-');
        $zip = new \ZipArchive();
        $this->assertTrue($zip->open($path, \ZipArchive::CREATE | \ZipArchive::OVERWRITE) === true);
        $zip->addFromString('[Content_Types].xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            . '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            . '<Default Extension="xml" ContentType="application/xml"/></Types>');
        $zip->addFromString('xl/workbook.xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
            . 'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
            . '<sheets><sheet name="Other" sheetId="1" r:id="rId1"/>'
            . '<sheet name="Sources" sheetId="2" r:id="rId2"/></sheets></workbook>');
        $zip->addFromString('xl/_rels/workbook.xml.rels', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            . '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/other.xml"/>'
            . '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sources.xml"/>'
            . '</Relationships>');
        $zip->addFromString('xl/worksheets/other.xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
            . '<row r="1"><c r="A1" t="inlineStr"><is><t>Wrong</t></is></c></row>'
            . '</sheetData></worksheet>');
        $inline = fn (string $ref, string $text) => '<c r="' . $ref . '" t="inlineStr"><is><t>'
            . htmlspecialchars($text, ENT_XML1 | ENT_QUOTES, 'UTF-8') . '</t></is></c>';
        $zip->addFromString('xl/worksheets/sources.xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
            . '<row r="1">'
            . $inline('A1', 'Website Name') . $inline('B1', 'Website URL')
            . '</row><row r="2">'
            . '<c r="A2" t="inlineStr"><is><r><t>Rich</t></r><r><t xml:space="preserve"> Source</t></r></is></c>'
            . $inline('B2', 'https://example.com/jobs')
            . '</row></sheetData></worksheet>');
        $zip->close();

        try {
            $preview = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/preview', [
                'file' => new UploadedFile($path, 'inline.xlsx', null, null, true),
                'sheet' => 'sources',
            ]);
            $preview->assertStatus(200);
            $this->assertTrue($preview->json('ok'));
            $this->assertSame(1, $preview->json('counts.valid'));
            $this->assertSame('Rich Source', $preview->json('valid.0.normalized.name'));
            $this->assertSame('https://example.com/jobs', $preview->json('valid.0.normalized.canonical_url'));

            $missing = $this->actingAs($user)->postJson('/api/v1/job-source-library/import/preview', [
                'file' => new UploadedFile($path, 'inline.xlsx', null, null, true),
                'sheet' => 'Does Not Exist',
            ]);
            $missing->assertStatus(200);
            $this->assertFalse($missing->json('ok'));
            $this->assertSame('sheet_not_found', $missing->json('reason'));
        } finally {
            @unlink($path);
        }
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
