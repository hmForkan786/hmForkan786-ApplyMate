<?php

namespace Tests\Feature\Jobs;

use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Http;
use Laravel\Sanctum\Sanctum;
use Tests\TestCase;

class JobLinkExtractTest extends TestCase
{
    use RefreshDatabase;

    protected function setUp(): void
    {
        parent::setUp();
        $this->app->bind(\App\Services\SourceValidationService::class, fn () => new \App\Services\SourceValidationService(
            static fn (string $host): ?string => match ($host) {
                'jobs.example.com', 'example.com' => '93.184.216.34',
                default => '127.0.0.1',
            },
        ));
        Sanctum::actingAs(User::factory()->create());
    }

    private function html(string $extra = ''): string
    {
        return '<!doctype html><html><head><title>Fallback Title</title>'.$extra.'</head><body><h1>H1 Title</h1></body></html>';
    }

    public function test_json_ld_job_posting_is_extracted(): void
    {
        $jsonLd = json_encode([
            '@context' => 'https://schema.org',
            '@graph' => [[
                '@type' => 'JobPosting',
                'title' => 'Senior Laravel Developer',
                'hiringOrganization' => ['@type' => 'Organization', 'name' => 'Acme Ltd'],
                'jobLocation' => ['@type' => 'Place', 'address' => [
                    'addressLocality' => 'Dhaka',
                    'addressCountry' => 'BD',
                ]],
                'description' => '<p>Build <strong>great</strong> things.</p>',
            ]],
        ]);
        Http::fake(['https://jobs.example.com/*' => Http::response(
            $this->html('<script type="application/ld+json">'.$jsonLd.'</script>'), 200)]);

        $response = $this->postJson('/api/v1/jobs/extract-link', ['url' => 'https://jobs.example.com/role/1']);

        $response->assertOk()
            ->assertJsonPath('title', 'Senior Laravel Developer')
            ->assertJsonPath('company_name', 'Acme Ltd')
            ->assertJsonPath('location', 'Dhaka, BD')
            ->assertJsonPath('description', 'Build great things.')
            ->assertJsonPath('method', 'json-ld')
            ->assertJsonPath('source_url', 'https://jobs.example.com/role/1');
    }

    public function test_opengraph_and_html_fallbacks_are_used(): void
    {
        Http::fake(['https://example.com/*' => Http::response($this->html(
            '<meta property="og:title" content="Platform Engineer">'
            .'<meta property="og:site_name" content="Example Corp">'
            .'<meta name="description" content="Work on the platform.">'
        ), 200)]);

        $this->postJson('/api/v1/jobs/extract-link', ['url' => 'https://example.com/jobs/9'])
            ->assertOk()
            ->assertJsonPath('title', 'Platform Engineer')
            ->assertJsonPath('company_name', 'Example Corp')
            ->assertJsonPath('description', 'Work on the platform.');
    }

    public function test_plain_html_title_and_domain_are_used(): void
    {
        Http::fake(['https://example.com/*' => Http::response($this->html(), 200)]);

        $this->postJson('/api/v1/jobs/extract-link', ['url' => 'https://example.com/jobs/10'])
            ->assertOk()
            ->assertJsonPath('title', 'Fallback Title')
            ->assertJsonPath('company_name', 'example.com')
            ->assertJsonPath('method', 'html');
    }

    public function test_non_http_scheme_is_rejected(): void
    {
        Http::fake();

        // file:// has no host (invalid_url); ftp:// is a valid URL but an unsafe scheme.
        $this->postJson('/api/v1/jobs/extract-link', ['url' => 'file:///C:/Windows/win.ini'])
            ->assertStatus(422)
            ->assertJsonPath('reason', 'invalid_url');
        $this->postJson('/api/v1/jobs/extract-link', ['url' => 'ftp://example.com/jobs.txt'])
            ->assertStatus(422)
            ->assertJsonPath('reason', 'unsafe_scheme');
        Http::assertNothingSent();
    }

    public function test_private_and_local_hosts_are_rejected(): void
    {
        Http::fake();

        foreach (['http://127.0.0.1:8080/api/v1/health', 'http://localhost/x', 'http://169.254.169.254/latest/meta-data/'] as $url) {
            $this->postJson('/api/v1/jobs/extract-link', ['url' => $url])
                ->assertStatus(422)
                ->assertJsonPath('reason', 'unsafe_host');
        }
        Http::assertNothingSent();
    }

    public function test_failed_fetch_returns_a_clear_error(): void
    {
        Http::fake(['https://jobs.example.com/*' => Http::response('server error', 500)]);

        $this->postJson('/api/v1/jobs/extract-link', ['url' => 'https://jobs.example.com/role/2'])
            ->assertStatus(422)
            ->assertJsonPath('reason', 'http_status');
    }

    public function test_url_is_required(): void
    {
        $this->postJson('/api/v1/jobs/extract-link', [])
            ->assertStatus(422)
            ->assertJsonValidationErrors('url');
    }
}
