<?php

use Illuminate\Auth\Access\AuthorizationException;
use Illuminate\Auth\AuthenticationException;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;
use App\Http\Middleware\TrackRuntimeActivity;
use App\Services\Ai\Exceptions\AiModelPolicyException;
use App\Services\Ai\Exceptions\AiParameterException;
use Illuminate\Validation\ValidationException;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;
use App\Support\RuntimeDataPaths;

// Packaged desktop runtime: keep all generated Laravel data outside the
// immutable install tree. This runs before the application is created so
// framework-supported path settings are read from clean configuration.
$packagedPaths = RuntimeDataPaths::fromEnvironment();
$packagedPaths->apply();
$packagedPaths->ensureDirectories();

$trustedHosts = array_values(array_filter(
    array_map('trim', explode(',', (string) env(
        'APP_TRUSTED_HOSTS',
        '^127\.0\.0\.1$,^localhost$',
    ))),
    static fn (string $host): bool => $host !== '',
));

$app = Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware) use ($trustedHosts) {
        // Host protection uses the explicit APP_TRUSTED_HOSTS allowlist parsed
        // above. Ports are not part of the host, so dynamically
        // allocated loopback ports are still accepted by the local default.
        // Subdomain matching stays disabled so "127.0.0.1.evil.com" and
        // "x.localhost" fail. In production the owner must add the exact
        // hosting hostname; wildcards remain rejected.
        //
        // Note: Laravel's TrustHosts middleware is intentionally inactive when
        // APP_ENV=local or while running the test suite. The packaged desktop
        // runtime and hosted deployments must use a non-local APP_ENV for this
        // to take effect.
        $middleware->trustHosts(at: $trustedHosts, subdomains: false);

        // TrustHosts only publishes the trusted list; Symfony validates the
        // Host header lazily. This global middleware forces the check so a
        // hostile Host is rejected with 400 before routing.
        $middleware->append(\App\Http\Middleware\EnforceTrustedHost::class);

        // Enable Sanctum stateful (SPA cookie/session) requests on api routes.
        $middleware->statefulApi();

        // Global named API limiter (per-user keying, env-configurable via
        // config/rate_limits.php). Laravel's throttle middleware returns a
        // JSON 429 with a Retry-After header for API/JSON requests. The
        // suspension gate runs on the same authenticated API pipeline so a
        // disabled account cannot keep using an existing session or token.
        $middleware->api(append: [
            'throttle:api',
            \App\Http\Middleware\EnsureAccountIsActive::class,
        ]);

        // Count ordinary application requests and enforce drain admission.
        // Control routes and health probes are excluded by the middleware.
        $middleware->append(TrackRuntimeActivity::class);

        // Security headers for document responses. API routes are not part of
        // the "web" group, so downloads and JSON responses are unaffected.
        $middleware->web(append: [
            \App\Http\Middleware\SecurityHeaders::class,
        ]);

        $middleware->alias([
            'admin' => \App\Http\Middleware\EnsureUserIsAdmin::class,
            'permission' => \App\Http\Middleware\EnsurePermission::class,
            'active' => \App\Http\Middleware\EnsureAccountIsActive::class,
        ]);
        // Override the default redirectGuestsTo callback (which calls route('login'))
        // so unauthenticated API requests throw AuthenticationException instead of
        // RouteNotFoundException. The exception handler then returns a JSON 401.
        $middleware->redirectGuestsTo(function (Request $request) {
            return null;
        });
    })
    ->withExceptions(function (Exceptions $exceptions) {
        // Responses rendered by the exception handler (host rejection 400,
        // 404, CSRF 419, ...) never pass through the "web" middleware group,
        // so apply the same security headers here. Binary/streamed responses
        // are skipped inside SecurityHeaders.
        $exceptions->respond(function (\Symfony\Component\HttpFoundation\Response $response) {
            return \App\Http\Middleware\SecurityHeaders::applyTo($response);
        });

        /**
         * API error hardening:
         * - Keep framework-handled validation/auth/authorization/HTTP semantics intact.
         * - For unexpected server errors on API/JSON requests, return a generic message
         *   and never expose stack traces, file paths, SQL, or sensitive details to clients.
         *   Full diagnostics remain available in server-side logs.
         */

        // Ensure API requests are treated as JSON so unauthenticated requests
        // return 401 JSON instead of attempting a redirect.
        $exceptions->shouldRenderJsonWhen(function (Request $request, \Throwable $e) {
            return $request->is('api/*') || $request->expectsJson();
        });

        // Explicitly handle unauthenticated API requests so they return a JSON 401
        // instead of attempting a redirect to a (possibly undefined) named 'login' route.
        $exceptions->render(function (AuthenticationException $e, Request $request) {
            if ($request->is('api/*') || $request->expectsJson()) {
                return response()->json([
                    'message' => 'Unauthenticated.',
                ], 401);
            }

            return null;
        });

        // Model-safety and parameter failures are client-visible fail-closed
        // decisions, not server errors. Reasons are fixed identifiers only.
        $exceptions->render(function (AiModelPolicyException $e, Request $request) {
            if (! $request->is('api/*') && ! $request->expectsJson()) {
                return null;
            }

            return response()->json([
                'message' => $e->getMessage(),
                'decision' => $e->decision,
            ], 422);
        });

        $exceptions->render(function (AiParameterException $e, Request $request) {
            if (! $request->is('api/*') && ! $request->expectsJson()) {
                return null;
            }

            return response()->json([
                'message' => $e->getMessage(),
                'unsupported' => $e->unsupported,
            ], 422);
        });

        $exceptions->render(function (\Throwable $e, Request $request) {
            if (! $request->is('api/*') && ! $request->expectsJson()) {
                return null;
            }

            if ($e instanceof ValidationException
                || $e instanceof AuthorizationException
                || $e instanceof HttpExceptionInterface) {
                // Let Laravel/Symfony produce the appropriate status and safe payload.
                return null;
            }

            report($e);

            return response()->json([
                'message' => 'Server error. Please try again later.',
            ], 500);
        });
    })->create();

// Windows drive-qualified APP_*_CACHE values are absolute only after the
// drive prefix (for example "C:\\") is registered. This must happen before
// any bootstrap/cache path is resolved during application boot.
foreach (['APP_CONFIG_CACHE', 'APP_SERVICES_CACHE', 'APP_PACKAGES_CACHE', 'APP_ROUTES_CACHE', 'APP_EVENTS_CACHE'] as $cacheKey) {
    $cacheValue = $_SERVER[$cacheKey] ?? $_ENV[$cacheKey] ?? getenv($cacheKey);
    if (is_string($cacheValue) && preg_match('/^[A-Za-z]:\\\\/', $cacheValue) === 1) {
        $app->addAbsoluteCachePathPrefix(substr($cacheValue, 0, 3));
    }
}

return $app;
