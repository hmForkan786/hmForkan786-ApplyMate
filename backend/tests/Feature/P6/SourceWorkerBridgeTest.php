<?php

namespace Tests\Feature\P6;

use App\Models\JobSource;
use App\Models\User;
use App\Services\SourceValidationService;
use App\Services\SourceWorkerBridgeService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class SourceWorkerBridgeTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        $this->app->instance(SourceValidationService::class,
            new SourceValidationService(fn (string $host) => '93.184.216.34'));
    }

    public function test_bridge_is_fail_closed_without_configuration(): void
    {
        config(['services.source_worker.url' => '', 'services.source_worker.secret' => '']);
        $bridge = app(SourceWorkerBridgeService::class);
        $this->assertFalse($bridge->configured());
        $this->assertSame('bridge_unconfigured', $bridge->submit('<html></html>', [], 'https://example.com')['reason']);
    }

    public function test_signed_bridge_payload_feeds_health_test(): void
    {
        config([
            'services.source_worker.url' => 'http://127.0.0.1:8100',
            'services.source_worker.secret' => 'isolated-bridge-secret-4b8e2d17',
            'services.source_worker.timeout' => 15,
        ]);
        $user = User::factory()->create();
        $source = JobSource::create(['user_id' => $user->id, 'name' => 'Worker Site',
            'canonical_url' => 'https://feed.example.com', 'integration_method' => 'APPROVED_HTML']);
        $html = '<html><body><a class="job-link" href="/jobs/1">Job</a></body></html>';

        Http::fake([
            '*' => Http::sequence()
                ->push($html, 200)
                ->push("User-agent: *\nAllow: /\n", 200)
                ->push($html, 200)
                ->push(['ok' => true, 'count' => 1, 'items' => [[
                    'title' => 'Engineer', 'company_name' => 'Example Co',
                    'description' => 'Build things', 'source_url' => 'https://feed.example.com/jobs/1',
                ]]], 200),
        ]);

        $response = $this->actingAs($user)->postJson('/api/v1/job-source-library/' . $source->id . '/test', [
            'integration_method' => 'APPROVED_HTML',
            'spec' => [
                'listing_url' => 'https://feed.example.com',
                'use_worker' => true,
                'selectors' => ['job_link' => 'a.job-link', 'title' => 'a.job-link'],
            ],
        ]);
        $response->assertStatus(200);
        $this->assertSame(1, $response->json('sample_count'));
        $this->assertTrue($response->json('normalization_ok'));

        Http::assertSent(function (Request $request): bool {
            if (! str_contains($request->url(), '/source-extract')) {
                return false;
            }
            $signature = $request->header('X-ApplyMate-Signature')[0] ?? '';
            $timestamp = $request->header('X-ApplyMate-Timestamp')[0] ?? '';
            $nonce = $request->header('X-ApplyMate-Nonce')[0] ?? '';
            $expected = hash_hmac('sha256', $timestamp . "\n" . $nonce . "\n" . $request->body(),
                'isolated-bridge-secret-4b8e2d17');

            return hash_equals($expected, $signature);
        });
    }
}
