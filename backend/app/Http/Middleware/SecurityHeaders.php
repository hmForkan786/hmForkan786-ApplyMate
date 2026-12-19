<?php

namespace App\Http\Middleware;

use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\BinaryFileResponse;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\HttpFoundation\StreamedResponse;

/**
 * Adds browser security headers to document and error responses.
 *
 * Registered on the "web" group for normal document responses, and reused by
 * the exception handler (see bootstrap/app.php) so responses that are rendered
 * outside the routing pipeline - host rejection, 404, 419, ... - carry the same
 * headers.
 *
 * Binary, streamed and download responses are never touched:
 * Content-Security-Policy and the related headers must not interfere with file
 * downloads or API payloads.
 */
class SecurityHeaders
{
    /**
     * Content Security Policy for the single-page application shell.
     *
     * The production Vite build ships external module scripts only (no inline
     * <script>), so script-src can stay strict. Inline style attributes are
     * still required by Vue's dynamic :style bindings.
     */
    private const CSP = "default-src 'self'; "
        ."script-src 'self'; "
        ."style-src 'self' 'unsafe-inline'; "
        ."img-src 'self' data: blob:; "
        ."font-src 'self' data:; "
        ."connect-src 'self'; "
        ."object-src 'none'; "
        ."base-uri 'self'; "
        ."form-action 'self'; "
        ."frame-ancestors 'none'";

    public function handle(Request $request, Closure $next): Response
    {
        return self::applyTo($next($request));
    }

    /**
     * Apply the approved headers when the response is a document or an error.
     */
    public static function applyTo(Response $response): Response
    {
        if (! self::appliesTo($response)) {
            return $response;
        }

        $response->headers->set('Content-Security-Policy', self::CSP);
        $response->headers->set('X-Content-Type-Options', 'nosniff');
        // Sanctum's stateful guard identifies the first-party SPA from the
        // Referer (GET) or Origin (POST) header. "no-referrer" suppresses the
        // Referer on same-origin GET XHRs, so session-authenticated reads such
        // as /api/v1/auth/me and /api/v1/dashboard are rejected with 401.
        // "same-origin" keeps cross-origin referrers suppressed while allowing
        // the local SPA to authenticate with its session cookie.
        $response->headers->set('Referrer-Policy', 'same-origin');
        $response->headers->set('X-Frame-Options', 'DENY');
        $response->headers->set('Permissions-Policy', 'geolocation=(), microphone=(), camera=()');

        // HSTS is only meaningful (and safe) once the app is actually served
        // over HTTPS. Local HTTP installs must never pin a browser to HTTPS.
        if (app()->bound('request') && request()->isSecure()) {
            $response->headers->set('Strict-Transport-Security', 'max-age=31536000; includeSubDomains');
        }

        // Error responses must not be cached; a successful document shell
        // already sets its own no-store header in routes/web.php.
        if ($response->getStatusCode() >= 400) {
            $response->headers->set('Cache-Control', 'no-store');
        }

        return $response;
    }

    /**
     * Determine whether the response is a document or an error page.
     */
    private static function appliesTo(Response $response): bool
    {
        if ($response instanceof BinaryFileResponse || $response instanceof StreamedResponse) {
            return false;
        }

        if ($response->getStatusCode() >= 400) {
            return true;
        }

        $contentType = strtolower((string) $response->headers->get('Content-Type'));

        return str_contains($contentType, 'text/html');
    }
}
