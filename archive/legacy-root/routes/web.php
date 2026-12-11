<?php

use Illuminate\Support\Facades\Route;

// ApplyMate Vue frontend entry point.
Route::get('/', function () {
    return view('app');
})->name('app');

// Serve the Vue application for any path not matched by another route,
// so that client-side Vue Router paths (/jobs, /applications, ...) work
// on direct loads and page refreshes. Fallback routes only fire when no
// other route (including the API routes) matches.
Route::fallback(function () {
    return view('app');
});
