<?php

namespace Tests\Feature\P6;

use App\Models\JobSource;
use App\Models\User;
use App\Services\SourceValidationService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class SourceDiagnosticsTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        $this->app->instance(SourceValidationService::class, new SourceValidationService(
            fn (string $host): ?string => '93.184.216.34',
        ));
    }

    private function source(User $user, string $url = 'https://example.com/jobs'): JobSource
    {
        return JobSource::create([
            'user_id' => $user->id,
            'name' => 'Site',
            'canonical_url' => $url,
            'lifecycle_status' => 'PENDING_REVIEW',
        ]);
    }

    private function fakePage(string $body, int $status = 200): void
    {
        Http::fake([
            'https://example.com/jobs' => Http::response($body, $status),
            'https://example.com/robots.txt' => Http::response("User-agent: *\nAllow: /\n", 200),
        ]);
    }

    public function test_listing_page_suggests_html_adapter(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs($user);
        $links = '';
        for ($i = 1; $i <= 6; $i++) {
            $links .= '<a href="/jobs/' . $i . '">Vacancy ' . $i . '</a>';
        }
        $this->fakePage('<html><head><title>Jobs</title></head><body>' . $links . '</body></html>');

        $response = $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose');

        $response->assertOk()
            ->assertJsonPath('classification', 'ok')
            ->assertJsonPath('suggested_method', 'APPROVED_HTML')
            ->assertJsonPath('signals.job_links', 6);
    }

    public function test_rss_feed_is_discovered_and_suggested(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs($user);
        $this->fakePage('<html><head><link rel="alternate" type="application/rss+xml" href="/feed.xml"></head><body><a href="/jobs/1">One</a></body></html>');

        $response = $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose');

        $response->assertOk()
            ->assertJsonPath('classification', 'ok')
            ->assertJsonPath('suggested_method', 'RSS_XML')
            ->assertJsonPath('suggested_rss_url', 'https://example.com/feed.xml');
    }

    public function test_blocked_page_is_reported(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs($user);
        $this->fakePage('<html><head><title>Just a moment...</title></head><body>Checking your browser</body></html>');

        $response = $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose');

        $response->assertOk()->assertJsonPath('classification', 'blocked');
        $this->assertStringContainsString('Cloudflare', $response->json('detail'));
    }

    public function test_javascript_shell_is_reported(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs($user);
        $scripts = str_repeat('<script src="/app.js"></script>', 16);
        $this->fakePage('<html><head><title>App</title></head><body><div id="app"></div>' . $scripts . '</body></html>');

        $response = $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose');

        $response->assertOk()->assertJsonPath('classification', 'js_only');
    }

    public function test_http_error_is_reported_as_blocked(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs($user);
        $this->fakePage('Forbidden', 403);

        $response = $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose');

        $response->assertOk()->assertJsonPath('classification', 'blocked');
    }

    public function test_other_users_source_is_not_diagnosable(): void
    {
        $user = User::factory()->create();
        $source = $this->source($user);
        Sanctum::actingAs(User::factory()->create());

        $this->postJson('/api/v1/job-source-library/' . $source->id . '/diagnose')->assertNotFound();
    }
}
