<?php

use App\Http\Controllers\Api\V1\AuthController;
use App\Http\Controllers\Api\V1\HealthController;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Route;

// Existing Phase 1.1 routes (preserved).
Route::get('/user', function (Request $request) {
    return $request->user();
})->middleware('auth:sanctum');

Route::get('/v1/health', HealthController::class)->name('api.v1.health');

// Runtime control API (loopback only, helper-authenticated; session leases are
// additionally protected by Sanctum because browsers register them).
Route::prefix('v1/runtime')->group(function (): void {
    Route::get('/activity', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'activity']);
    Route::get('/status', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'status']);
    Route::post('/drain', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'drain']);
    Route::post('/exit', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'exit']);

    Route::middleware('auth:sanctum')->group(function (): void {
        Route::post('/session/register', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'registerSession']);
        Route::post('/session/heartbeat', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'heartbeatSession']);
        Route::post('/session/unknown', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'markSessionUnknown']);
        Route::post('/session/release', [\App\Http\Controllers\Api\V1\RuntimeControlController::class, 'releaseSession']);
    });
});

// Authentication (session-based SPA auth via Sanctum).
Route::prefix('v1/auth')->group(function (): void {
    Route::post('/register', [AuthController::class, 'register'])->middleware('throttle:5,1');
    Route::post('/login', [AuthController::class, 'login'])->middleware('throttle:5,1');

    Route::middleware('auth:sanctum')->group(function (): void {
        Route::get('/me', [AuthController::class, 'me']);
        Route::post('/logout', [AuthController::class, 'logout']);
    });
});

Route::prefix('v1/profile')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\ProfileController::class, 'show']);
    Route::put('/', [\App\Http\Controllers\Api\V1\ProfileController::class, 'update']);

    Route::get('/skills', [\App\Http\Controllers\Api\V1\ProfileController::class, 'skillsIndex']);
    Route::post('/skills', [\App\Http\Controllers\Api\V1\ProfileController::class, 'addSkill']);
    Route::delete('/skills/{skill}', [\App\Http\Controllers\Api\V1\ProfileController::class, 'removeSkill']);

    Route::get('/educations', [\App\Http\Controllers\Api\V1\EducationController::class, 'index']);
    Route::post('/educations', [\App\Http\Controllers\Api\V1\EducationController::class, 'store']);
    Route::put('/educations/{education}', [\App\Http\Controllers\Api\V1\EducationController::class, 'update']);
    Route::delete('/educations/{education}', [\App\Http\Controllers\Api\V1\EducationController::class, 'destroy']);

    Route::get('/experiences', [\App\Http\Controllers\Api\V1\ExperienceController::class, 'index']);
    Route::post('/experiences', [\App\Http\Controllers\Api\V1\ExperienceController::class, 'store']);
    Route::put('/experiences/{experience}', [\App\Http\Controllers\Api\V1\ExperienceController::class, 'update']);
    Route::delete('/experiences/{experience}', [\App\Http\Controllers\Api\V1\ExperienceController::class, 'destroy']);

    Route::get('/resumes', [\App\Http\Controllers\Api\V1\ResumeController::class, 'index']);
    Route::post('/resumes', [\App\Http\Controllers\Api\V1\ResumeController::class, 'store']);
    Route::get('/resumes/{resume}/download', [\App\Http\Controllers\Api\V1\ResumeController::class, 'download']);
    Route::delete('/resumes/{resume}', [\App\Http\Controllers\Api\V1\ResumeController::class, 'destroy']);
});

// Jobs (authenticated).
Route::prefix('v1/jobs')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\JobController::class, 'index']);
    Route::get('/recommended', [\App\Http\Controllers\Api\V1\JobController::class, 'recommended']);
    Route::post('/', [\App\Http\Controllers\Api\V1\JobController::class, 'store']);
    Route::get('/saved', [\App\Http\Controllers\Api\V1\JobController::class, 'saved']);
    Route::get('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'show']);
    Route::put('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'update']);
    Route::delete('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'destroy']);
    Route::post('/{job}/save', [\App\Http\Controllers\Api\V1\JobController::class, 'save']);
    Route::delete('/{job}/save', [\App\Http\Controllers\Api\V1\JobController::class, 'unsave']);
});

// Applications (authenticated).
Route::prefix('v1/applications')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'store']);
    Route::get('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'show']);
    Route::put('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'update']);
    Route::delete('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'destroy']);
    Route::patch('/{application}/status', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'updateStatus']);
});
