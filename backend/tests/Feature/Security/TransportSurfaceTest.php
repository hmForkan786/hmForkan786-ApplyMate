<?php

namespace Tests\Feature\Security;

use App\Http\Middleware\SecurityHeaders;
use Symfony\Component\HttpFoundation\BinaryFileResponse;
use Symfony\Component\HttpFoundation\StreamedResponse;

class TransportSurfaceTest extends SecurityTestCase
{
    public function test_unknown_api_path_returns_json_404(): void
    {
        $response = $this->getJson('/api/v1/does-not-exist');

        $response->assertNotFound();
        $this->assertStringContainsString(
            'application/json',
            (string) $response->headers->get('Content-Type'),
        );
        $this->assertStringNotContainsString('<!DOCTYPE', (string) $response->getContent());
        $this->assertStringNotContainsString('id="app"', (string) $response->getContent());
    }

    public function test_unauthenticated_api_request_returns_json_401(): void
    {
        $this->getJson('/api/v1/auth/me')
            ->assertUnauthorized()
            ->assertJsonPath('message', 'Unauthenticated.');
    }

    public function test_html_shell_receives_security_headers(): void
    {
        $response = $this->get('/');

        $response->assertOk();

        $csp = (string) $response->headers->get('Content-Security-Policy');
        $this->assertStringContainsString("default-src 'self'", $csp);
        $this->assertStringContainsString("script-src 'self'", $csp);
        $this->assertStringContainsString("style-src 'self' 'unsafe-inline'", $csp);
        $this->assertStringContainsString("object-src 'none'", $csp);
        $this->assertStringContainsString("frame-ancestors 'none'", $csp);

        $response->assertHeader('X-Content-Type-Options', 'nosniff');
        $response->assertHeader('Referrer-Policy', 'same-origin');
        $response->assertHeader('X-Frame-Options', 'DENY');
        $response->assertHeader('Permissions-Policy', 'geolocation=(), microphone=(), camera=()');

        $this->assertStringContainsString(
            'no-store',
            (string) $response->headers->get('Cache-Control'),
        );
    }

    public function test_deep_link_returns_the_shell_with_no_store(): void
    {
        $response = $this->get('/jobs');

        $response->assertOk();
        $response->assertSee('id="app"', false);
        $this->assertStringContainsString(
            'no-store',
            (string) $response->headers->get('Cache-Control'),
        );
    }

    public function test_reserved_prefixes_are_not_served_the_html_shell(): void
    {
        $notFound = [
            '/sanctum/does-not-exist',
            '/build/does-not-exist',
            '/spa/does-not-exist',
            '/assets/does-not-exist',
        ];

        foreach ($notFound as $path) {
            $response = $this->get($path);

            $response->assertNotFound();
            $this->assertStringNotContainsString('id="app"', (string) $response->getContent(), $path);
        }

        // "/storage/*" is a framework route for signed file delivery. An
        // unsigned path is refused (403 outside production, 404 inside it) and
        // must never fall through to the SPA shell.
        $storage = $this->get('/storage/does-not-exist');

        $this->assertContains($storage->getStatusCode(), [403, 404]);
        $this->assertStringNotContainsString('id="app"', (string) $storage->getContent());
    }

    public function test_security_headers_are_not_applied_to_api_responses(): void
    {
        $response = $this->getJson('/api/v1/health');

        $response->assertOk();
        $response->assertHeaderMissing('Content-Security-Policy');
        $response->assertHeaderMissing('X-Frame-Options');
    }

    public function test_error_responses_carry_security_headers(): void
    {
        // Production so host validation and CSRF actually run.
        $this->enforceTrustedHosts();

        $cases = [
            'host rejection 400' => $this->get($this->hostUrl('evil.example.com')),
            'api 404' => $this->getJson('/api/v1/does-not-exist'),
            'api 401' => $this->getJson('/api/v1/auth/me'),
            'csrf 419' => $this->postJson(
                $this->hostUrl('127.0.0.1:8088', '/api/v1/auth/login'),
                ['email' => 'nobody@example.com', 'password' => 'password'],
                $this->spaHeaders('http://127.0.0.1:8088'),
            ),
        ];

        foreach ($cases as $label => $response) {
            $this->assertSecurityHeaders($response, $label);
            $this->assertStringContainsString(
                'no-store',
                (string) $response->headers->get('Cache-Control'),
                $label,
            );
        }
    }

    public function test_binary_and_streamed_responses_are_never_modified(): void
    {
        $binary = new BinaryFileResponse(__FILE__);
        $this->assertSame($binary, SecurityHeaders::applyTo($binary));
        $this->assertFalse($binary->headers->has('Content-Security-Policy'));

        $streamed = new StreamedResponse(fn () => null);
        $streamed->setStatusCode(500);
        $this->assertSame($streamed, SecurityHeaders::applyTo($streamed));
        $this->assertFalse($streamed->headers->has('Content-Security-Policy'));
        $this->assertFalse($streamed->headers->has('X-Frame-Options'));
    }

    /**
     * @param  \Illuminate\Testing\TestResponse  $response
     */
    private function assertSecurityHeaders($response, string $label): void
    {
        $csp = (string) $response->headers->get('Content-Security-Policy');

        $this->assertStringContainsString("default-src 'self'", $csp, $label);
        $this->assertStringContainsString("frame-ancestors 'none'", $csp, $label);
        $response->assertHeader('X-Content-Type-Options', 'nosniff');
        $response->assertHeader('Referrer-Policy', 'same-origin');
        $response->assertHeader('X-Frame-Options', 'DENY');
        $response->assertHeader('Permissions-Policy', 'geolocation=(), microphone=(), camera=()');
    }
}
