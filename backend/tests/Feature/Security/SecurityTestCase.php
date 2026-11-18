<?php

namespace Tests\Feature\Security;

use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Request as SymfonyRequest;
use Tests\TestCase;

abstract class SecurityTestCase extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();

        // A real desktop client performs each request in a fresh process
        // cycle, but PHPUnit reuses one application instance. Forget cached
        // guards so every simulated request authenticates from its own
        // cookie/session state instead of a previous request's in-memory user.
        $this->forgetGuards();
    }

    /**
     * Laravel's TrustHosts middleware only validates hosts when the
     * application is not "local" and is not running unit tests. Symfony also
     * remembers trusted hosts statically, so reset that state between tests.
     */
    protected function tearDown(): void
    {
        SymfonyRequest::setTrustedHosts([]);

        parent::tearDown();
    }

    /**
     * Present a non-local, non-testing environment for the duration of one
     * test so the real trusted-host (and CSRF) middleware actually runs.
     */
    protected function enforceTrustedHosts(): void
    {
        $this->app['env'] = 'production';
    }

    /**
     * Drop cached auth guard instances so the next simulated request resolves
     * its user from the request itself.
     */
    protected function forgetGuards(): void
    {
        $this->app['auth']->forgetGuards();
    }

    /**
     * Clear in-process session state as well.
     *
     * PHPUnit reuses one application instance for every request in a test, so
     * the array session store keeps attributes that a real single-request
     * process would never share. Use this when asserting that a request did
     * NOT establish a session.
     */
    protected function forgetSessionState(): void
    {
        $this->app['session']->driver()->flush();
        $this->forgetGuards();
    }

    /**
     * Build an absolute loopback URL.
     *
     * The test client derives the request host from the URI, not from a "Host"
     * header: Symfony's Request::create() overwrites HTTP_HOST with the host
     * parsed out of the URI. Host-based behaviour must therefore be exercised
     * with an absolute URL.
     */
    protected function hostUrl(string $host, string $path = '/'): string
    {
        return 'http://'.$host.'/'.ltrim($path, '/');
    }

    /**
     * First-party SPA headers. Sanctum decides whether a request is "stateful"
     * from the Referer/Origin, so both must point at the exact origin (host and
     * port) the request is sent to.
     *
     * @return array<string, string>
     */
    protected function spaHeaders(string $origin): array
    {
        return [
            'Referer' => $origin.'/',
            'Origin' => $origin,
        ];
    }

    /**
     * Extract a (decrypted) response cookie so it can be replayed on the next
     * request. The test client re-encrypts cookies on the way out.
     *
     * @return array<string, string>
     */
    protected function cookieFor(TestResponse $response, ?string $name = null): array
    {
        $name ??= (string) config('session.cookie');
        $cookie = $response->getCookie($name);

        return $cookie === null ? [] : [$name => $cookie->getValue()];
    }
}
