<?php

namespace Tests\Feature\P6;

use App\Models\JobSource;
use App\Models\SourceAdapterVersion;
use App\Models\SourceIntegration;
use App\Models\User;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiResponse;
use App\Services\Ai\DTOs\AiUsage;
use App\Services\SourceAdapterSpecValidator;
use App\Services\SourceStructureAnalyzerService;
use App\Services\SourceValidationService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class SourceAnalyzerTest extends TestCase
{
    use RefreshDatabase;

    private const FIXTURE = '<div class="jobs-list"><div class="job-card">'
        . '<h2 class="job-title">Software Developer</h2><span class="company">Acme</span>'
        . '<p class="description">Build secure services</p>'
        . '<a class="job-link" href="/jobs/1">View job</a></div></div>';

    protected function setUp(): void
    {
        parent::setUp();
        $this->app->instance(SourceValidationService::class,
            new SourceValidationService(fn (string $host) => '93.184.216.34'));
    }

    public function test_deterministic_analyzer_produces_validated_spec(): void
    {
        $user = User::factory()->create();
        $source = JobSource::create(['user_id' => $user->id, 'name' => 'Site',
            'canonical_url' => 'https://example.com', 'lifecycle_status' => 'PENDING_REVIEW']);

        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/' . $source->id . '/analyze', [
            'mode' => 'deterministic',
            'html' => self::FIXTURE,
            'fixture_html' => self::FIXTURE,
        ]);
        $response->assertStatus(200);
        $this->assertSame('APPROVED_HTML', $response->json('spec.integration_method'));
        $this->assertTrue($response->json('validation.ok'));
        $this->assertSame('Software Developer', $response->json('validation.fixture.sample.title'));
    }

    public function test_ai_suggestion_requires_consent_and_explicit_approval(): void
    {
        $user = User::factory()->create();
        $source = JobSource::create(['user_id' => $user->id, 'name' => 'Site',
            'canonical_url' => 'https://example.com', 'lifecycle_status' => 'PENDING_REVIEW']);
        $integration = SourceIntegration::create([
            'user_id' => $user->id, 'job_source_id' => $source->id,
            'integration_method' => 'APPROVED_HTML', 'config' => [],
        ]);

        $spec = [
            'version' => '1.0',
            'integration_method' => 'APPROVED_HTML',
            'selectors' => [
                'listing_container' => 'div.job-card',
                'job_link' => 'a.job-link',
                'title' => 'h2.job-title',
                'company' => 'span.company',
                'description' => 'p.description',
            ],
            'pagination' => ['pattern' => 'https://example.com/jobs?page={page}'],
            'signals' => ['json_ld' => false, 'rss_hint' => '', 'api_hint' => ''],
        ];
        $mockResponse = new AiResponse(
            content: json_encode($spec) ?: '',
            provider: 'mock',
            model: 'mock-model',
            usage: new AiUsage(10, 5, 15),
        );
        $this->mock(AiService::class, function ($mock) use ($mockResponse) {
            $mock->shouldReceive('chat')->andReturn($mockResponse);
        });

        $this->actingAs($user)->postJson('/api/v1/job-source-library/' . $source->id . '/analyze', [
            'mode' => 'ai', 'html' => self::FIXTURE, 'fixture_html' => self::FIXTURE,
            'source_integration_id' => $integration->id,
        ])->assertStatus(422);

        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/' . $source->id . '/analyze', [
            'mode' => 'ai', 'html' => self::FIXTURE, 'fixture_html' => self::FIXTURE,
            'consent' => 'ALLOW_AI_ANALYSIS', 'source_integration_id' => $integration->id,
        ]);
        $response->assertStatus(200);
        $this->assertFalse($response->json('approved'));
        $versionId = (int) $response->json('adapter_version_id');

        $version = SourceAdapterVersion::findOrFail($versionId);
        $this->assertFalse((bool) $version->approved);
        $this->assertSame($spec, $version->spec);

        $this->actingAs($user)->postJson('/api/v1/job-source-library/adapters/' . $versionId . '/approve', [
            'fixture_html' => self::FIXTURE, 'confirm' => 'APPROVE_ADAPTER',
        ])->assertStatus(200);
        $this->assertTrue((bool) $version->fresh()->approved);
        $extracted = app(SourceAdapterSpecValidator::class)->extractItems($spec, self::FIXTURE);
        $this->assertCount(1, $extracted);
        $this->assertSame('Software Developer', $extracted[0]['title']);
    }

    public function test_extraction_is_scoped_per_job_card(): void
    {
        $html = '<div class="jobs-list">'
            . '<div class="job-card"><h2 class="job-title">First Job</h2><span class="company">Acme</span>'
            . '<p class="description">First description</p><a class="job-link" href="/jobs/1">View job</a></div>'
            . '<div class="job-card"><h2 class="job-title">Second Job</h2><span class="company">Beta</span>'
            . '<p class="description">Second description</p><a class="job-link" href="/jobs/2">View job</a></div>'
            . '</div>';
        $spec = [
            'version' => '1.0',
            'integration_method' => 'APPROVED_HTML',
            'selectors' => [
                'listing_container' => 'div.job-card',
                'job_link' => 'a.job-link',
                'title' => 'h2.job-title',
                'company' => 'span.company',
                'description' => 'p.description',
            ],
            'pagination' => ['pattern' => 'https://example.com/jobs?page={page}'],
            'signals' => ['json_ld' => false, 'rss_hint' => '', 'api_hint' => ''],
        ];

        $items = app(SourceAdapterSpecValidator::class)->extractItems($spec, $html);

        $this->assertCount(2, $items);
        $this->assertSame('First Job', $items[0]['title']);
        $this->assertSame('Acme', $items[0]['company_name']);
        $this->assertSame('Second Job', $items[1]['title']);
        $this->assertSame('Beta', $items[1]['company_name']);
    }

    public function test_adapter_spec_rejects_code_and_unsafe_urls(): void
    {
        $validator = app(SourceAdapterSpecValidator::class);
        $base = app(SourceStructureAnalyzerService::class)->deterministic(self::FIXTURE)['spec'];

        $bad = $base;
        $bad['selectors']['title'] = 'h2:eval(alert(1))';
        $result = $validator->validate($bad, self::FIXTURE);
        $this->assertFalse($result['ok']);
        $this->assertSame('unsafe_spec', $result['reason']);

        $bad = $base;
        $bad['pagination']['pattern'] = 'file:///etc/passwd';
        $result = $validator->validate($bad, self::FIXTURE);
        $this->assertFalse($result['ok']);

        $bad = $base;
        unset($bad['selectors']['title']);
        $result = $validator->validate($bad, self::FIXTURE);
        $this->assertFalse($result['ok']);
        $this->assertSame('schema_required', $result['reason']);
    }
}
