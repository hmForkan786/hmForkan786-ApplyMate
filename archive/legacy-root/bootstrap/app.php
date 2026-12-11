<?php

use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use App\Http\Middleware\TrackRuntimeActivity;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware) {
        // Enable Sanctum stateful (SPA cookie/session) requests on api routes.
        $middleware->statefulApi();

        // Count ordinary application requests and enforce drain admission.
        $middleware->append(TrackRuntimeActivity::class);
    })
    ->withExceptions(function (Exceptions $exceptions) {
        //
    })->create();
