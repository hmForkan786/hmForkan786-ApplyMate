<?php

use Illuminate\Auth\Access\AuthorizationException;
use Illuminate\Auth\AuthenticationException;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;
use Illuminate\Validation\ValidationException;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware) {
        // Host protection: only accept loopback hosts. Ports are not part of the
        // host, so any dynamically allocated loopback port is accepted. Subdomain
        // matching is disabled so "127.0.0.1.evil.com" and "x.localhost" fail.
        //
        // Note: Laravel's TrustHosts middleware is intentionally inactive when
        // APP_ENV=local or while running the test suite. The packaged desktop
        // runtime must use a non-local APP_ENV (e.g. production) for this to
        // take effect.
        $middleware->trustHosts(at: [
            '^127\.0\.0\.1$',
            '^localhost$',
        ], subdomains: false);

        // TrustHosts only publishes the trusted list; Symfony validates the
        // Host header lazily. This global middleware forces the check so a
        // hostile Host is rejected with 400 before routing.
        $middleware->append(\App\Http\Middleware\EnforceTrustedHost::class);

        // Enable Sanctum stateful (SPA cookie/session) requests on api routes.
        $middleware->statefulApi();

        // Security headers for document responses. API routes are not part of
        // the "web" group, so downloads and JSON responses are unaffected.
        $middleware->web(append: [
            \App\Http\Middleware\SecurityHeaders::class,
        ]);

        $middleware->alias([
            'admin' => \App\Http\Middleware\EnsureUserIsAdmin::class,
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
