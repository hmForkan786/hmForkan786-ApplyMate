<?php

use Illuminate\Http\Request;
use Illuminate\Support\Facades\Route;

// ApplyMate Vue frontend entry point.
Route::get('/', function () {
    return response()
        ->view('app')
        ->header('Cache-Control', 'no-store');
})->name('app');

// Serve the Vue application shell for client-side routes (/jobs,
// /applications/{id}, ...) so direct loads and refreshes work.
//
// Fallbacks only fire when no other route matches, and are GET-only. Reserved
// prefixes are excluded explicitly: without this, an unknown API path would
// receive the HTML shell with a 200 status instead of Laravel's JSON 404.
Route::fallback(function (Request $request) {
    if ($request->is('api/*', 'sanctum/*', 'storage/*', 'build/*', 'spa/*', 'assets/*')) {
        abort(404);
    }

    return response()
        ->view('app')
        ->header('Cache-Control', 'no-store');
});
