<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * Forces trusted-host validation on every request.
 *
 * Laravel's TrustHosts middleware only *publishes* the trusted host list.
 * Symfony validates the Host header lazily, the first time the host is read.
 * Most JSON API endpoints never read the host, so without this middleware a
 * request carrying a hostile Host header would be served normally.
 *
 * Reading the host here makes the check eager: an untrusted Host raises
 * Symfony's SuspiciousOperationException, which Laravel maps to a 400 response
 * before routing or any controller runs.
 *
 * When no trusted hosts are configured (APP_ENV=local, or the test suite),
 * Symfony accepts any host and this middleware is a no-op. The packaged
 * desktop runtime must therefore use a non-local APP_ENV.
 */
class EnforceTrustedHost
{
    public function handle(Request $request, Closure $next): Response
    {
        // Triggers host validation and caches the parsed host on the request.
        $request->getHost();

        return $next($request);
    }
}
