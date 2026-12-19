<?php

namespace Tests\Feature\P6;

use App\Services\SourceBrowserFetchService;
use App\Services\SourceValidationService;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class SourceBrowserFetchTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();
        $this->app->instance(SourceValidationService::class, new SourceValidationService(
            fn (string $host): ?string => $host === 'example.com' ? '93.184.216.34' : '127.0.0.1',
        ));
        config([
            'services.browser_worker.url' => 'http://127.0.0.1:8100',
            'services.browser_worker.token' => 'test-worker-token',
        ]);
    }

    public function test_unconfigured_worker_fails_closed(): void
    {
        config(['services.browser_worker.token' => '']);

        $result = app(SourceBrowserFetchService::class)->fetch('https://example.com/jobs');

        $this->assertFalse($result['ok']);
        $this->assertSame('browser_worker_unconfigured', $result['reason']);
    }

    public function test_non_loopback_http_endpoint_is_refused(): void
    {
        config(['services.browser_worker.url' => 'http://192.168.1.10:8100']);

        $result = app(SourceBrowserFetchService::class)->fetch('https://example.com/jobs');

        $this->assertFalse($result['ok']);
        $this->assertSame('browser_worker_unconfigured', $result['reason']);
    }

    public function test_unsafe_source_url_is_rejected_before_the_worker_is_called(): void
    {
        Http::fake();

        $result = app(SourceBrowserFetchService::class)->fetch('http://localhost/jobs');

        $this->assertFalse($result['ok']);
        $this->assertSame('unsafe_host', $result['reason']);
        Http::assertNothingSent();
    }

    public function test_rendered_html_is_returned(): void
    {
        Http::fake([
            'http://127.0.0.1:8100/render' => Http::response([
                'ok' => true,
                'html' => '<html><body>Rendered</body></html>',
                'bytes' => 33,
            ]),
        ]);

        $result = app(SourceBrowserFetchService::class)->fetch('https://example.com/jobs');

        $this->assertTrue($result['ok']);
        $this->assertSame('<html><body>Rendered</body></html>', $result['html']);
        Http::assertSent(fn ($request) => $request->url() === 'http://127.0.0.1:8100/render'
            && $request->hasHeader('X-Worker-Token', 'test-worker-token'));
    }

    public function test_worker_error_response_fails_closed(): void
    {
        Http::fake(['http://127.0.0.1:8100/render' => Http::response(['detail' => 'render failed'], 502)]);

        $result = app(SourceBrowserFetchService::class)->fetch('https://example.com/jobs');

        $this->assertFalse($result['ok']);
        $this->assertSame('browser_worker_http_502', $result['reason']);
    }

    public function test_oversized_rendered_body_is_rejected(): void
    {
        Http::fake([
            'http://127.0.0.1:8100/render' => Http::response(['ok' => true, 'html' => str_repeat('a', 2097153)]),
        ]);

        $result = app(SourceBrowserFetchService::class)->fetch('https://example.com/jobs');

        $this->assertFalse($result['ok']);
        $this->assertSame('browser_body_too_large', $result['reason']);
    }
}
