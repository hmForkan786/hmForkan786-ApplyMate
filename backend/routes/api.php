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

// Dashboard (authenticated).
Route::get('/v1/dashboard', [\App\Http\Controllers\Api\V1\DashboardController::class, 'index'])->middleware('auth:sanctum');

// Notifications (authenticated).
Route::prefix('v1/notifications')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\NotificationController::class, 'index']);
    Route::get('/unread-count', [\App\Http\Controllers\Api\V1\NotificationController::class, 'unreadCount']);
    Route::patch('/{notification}/read', [\App\Http\Controllers\Api\V1\NotificationController::class, 'markRead']);
    Route::post('/read-all', [\App\Http\Controllers\Api\V1\NotificationController::class, 'markAllRead']);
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

// Resume analysis (authenticated).
Route::prefix('v1/profile/resume-analysis')->middleware('auth:sanctum')->group(function (): void {
    Route::post('/analyze', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'analyze']);
    Route::get('/latest', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'latest']);
    Route::get('/history', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'history']);
    Route::post('/apply-suggestions', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'applySuggestions']);
});

// Resume analysis (authenticated).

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

// AI provider (authenticated; admin-only for mutations).
Route::prefix('v1/ai')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/providers', [\App\Http\Controllers\Api\V1\AiController::class, 'providers']);
    Route::get('/settings', [\App\Http\Controllers\Api\V1\AiController::class, 'settings']);
    Route::get('/usage', [\App\Http\Controllers\Api\V1\AiController::class, 'usage'])->middleware('admin');
    Route::put('/settings', [\App\Http\Controllers\Api\V1\AiController::class, 'updateSettings'])->middleware('admin');
    Route::post('/test', [\App\Http\Controllers\Api\V1\AiController::class, 'test'])->middleware('admin');
});

Route::prefix('v1/applications')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'store']);
    Route::get('/actions', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'actions']);
    Route::get('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'show']);
    Route::put('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'update']);
    Route::delete('/{application}', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'destroy']);
    Route::patch('/{application}/status', [\App\Http\Controllers\Api\V1\ApplicationController::class, 'updateStatus']);

    Route::get('/{application}/interview-preparation', [\App\Http\Controllers\Api\V1\InterviewPreparationController::class, 'show']);
    Route::post('/{application}/interview-preparation', [\App\Http\Controllers\Api\V1\InterviewPreparationController::class, 'generate']);
    Route::patch('/{application}/interview-preparation', [\App\Http\Controllers\Api\V1\InterviewPreparationController::class, 'update']);

    Route::get('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'show']);
    Route::post('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'generate']);
    Route::patch('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'update']);
});

// Application preparation (authenticated).
Route::prefix('v1/applications/{application}/preparation')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'show']);
    Route::post('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'prepare']);
    Route::post('/regenerate', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'regenerate']);
    Route::patch('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'update']);
});

// Document export (authenticated).
Route::prefix('v1/applications/{application}/export')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/cover-letter/pdf', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'coverLetterPdf']);
    Route::get('/cover-letter/docx', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'coverLetterDocx']);
    Route::get('/resume/docx', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'resumeDocx']);
    Route::get('/resume/pdf', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'resumePdf']);
});

// Job search preferences (authenticated).
Route::prefix('v1/job-preferences')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\JobPreferenceController::class, 'show']);
    Route::put('/', [\App\Http\Controllers\Api\V1\JobPreferenceController::class, 'update']);
    Route::delete('/', [\App\Http\Controllers\Api\V1\JobPreferenceController::class, 'destroy']);
});

// Saved searches & job alerts (authenticated, user-owned).
Route::prefix('v1/saved-searches')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'store']);
    Route::get('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'show']);
    Route::put('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'update']);
    Route::delete('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'destroy']);
});

// Job sources & import (admin).
Route::prefix('v1/job-sources')->middleware(['auth:sanctum', 'admin'])->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'store']);
    Route::put('/{source}', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'update']);
    Route::delete('/{source}', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'destroy']);
    Route::post('/{source}/import', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'import']);
    Route::post('/{source}/import/queue', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'queueImport']);
    Route::post('/{source}/retry', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'retry']);
    Route::patch('/{source}/schedule', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'schedule']);
    Route::get('/{source}/import-history', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'importHistory']);
});
Route::get('/v1/job-imports', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'imports'])->middleware(['auth:sanctum', 'admin']);

// Browser automation (authenticated).
Route::prefix('v1/browser-tasks')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/health', [\App\Http\Controllers\Api\V1\BrowserTaskController::class, 'health']);
    Route::get('/', [\App\Http\Controllers\Api\V1\BrowserTaskController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\BrowserTaskController::class, 'store']);
    Route::post('/{task}/retry', [\App\Http\Controllers\Api\V1\BrowserTaskController::class, 'retry']);
});

// Application readiness & pre-apply checklist (authenticated).
Route::middleware('auth:sanctum')->group(function (): void {
    Route::get('/v1/jobs/{job}/readiness', [\App\Http\Controllers\Api\V1\ApplicationReadinessController::class, 'showForJob']);
    Route::get('/v1/applications/{application}/readiness', [\App\Http\Controllers\Api\V1\ApplicationReadinessController::class, 'showForApplication']);
    Route::post('/v1/applications/{application}/readiness', [\App\Http\Controllers\Api\V1\ApplicationReadinessController::class, 'updateProgress']);
});

// Application workflow (authenticated).
Route::middleware('auth:sanctum')->group(function (): void {
    Route::get('/v1/jobs/{job}/workflow', [\App\Http\Controllers\Api\V1\ApplicationWorkflowController::class, 'show']);
    Route::get('/v1/applications/{application}/workflow', [\App\Http\Controllers\Api\V1\ApplicationWorkflowController::class, 'showForApplication']);
});

// Application execution assistant (authenticated, manual-only, explicit confirmation).
Route::middleware('auth:sanctum')->group(function (): void {
    Route::get('/v1/applications/{application}/execution', [\App\Http\Controllers\Api\V1\ApplicationExecutionController::class, 'show']);
    Route::post('/v1/applications/{application}/execution/prepare', [\App\Http\Controllers\Api\V1\ApplicationExecutionController::class, 'prepare']);
    Route::patch('/v1/applications/{application}/execution', [\App\Http\Controllers\Api\V1\ApplicationExecutionController::class, 'review']);
    Route::post('/v1/applications/{application}/execution/confirm', [\App\Http\Controllers\Api\V1\ApplicationExecutionController::class, 'confirm']);
});

// Application analytics (authenticated).
Route::middleware('auth:sanctum')->group(function (): void {
    Route::get('/v1/analytics/applications', [\App\Http\Controllers\Api\V1\AnalyticsController::class, 'index']);
});
