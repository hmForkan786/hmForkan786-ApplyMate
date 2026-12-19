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

    Route::get('/completeness', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'completeness']);
    Route::post('/ai-consent', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'consent']);
    Route::get('/certifications', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'certifications']);
    Route::post('/certifications', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'storeCertification']);
    Route::delete('/certifications/{certification}', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'deleteCertification']);
    Route::get('/projects', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'projects']);
    Route::post('/projects', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'storeProject']);
    Route::delete('/projects/{project}', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'deleteProject']);
    Route::get('/languages', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'languages']);
    Route::post('/languages', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'storeLanguage']);
    Route::delete('/languages/{language}', [\App\Http\Controllers\Api\V1\CareerProfileController::class, 'deleteLanguage']);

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
    Route::post('/analyze', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'analyze'])->middleware('throttle:api-ai');
    Route::get('/latest', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'latest']);
    Route::get('/history', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'history']);
    Route::post('/apply-suggestions', [\App\Http\Controllers\Api\V1\ResumeAnalysisController::class, 'applySuggestions'])->middleware('throttle:api-ai');
});

// Resume analysis (authenticated).

// Jobs (authenticated).
Route::prefix('v1/jobs')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\JobController::class, 'index']);
    Route::get('/recommended', [\App\Http\Controllers\Api\V1\JobController::class, 'recommended']);
    Route::post('/', [\App\Http\Controllers\Api\V1\JobController::class, 'store']);
    Route::post('/extract-link', [\App\Http\Controllers\Api\V1\JobController::class, 'extractLink'])->middleware('throttle:api-import');
    Route::get('/saved', [\App\Http\Controllers\Api\V1\JobController::class, 'saved']);
    Route::get('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'show']);
    // Job listings are a shared catalogue. Editing or deleting one is an
    // administrative action; ordinary users can add and save listings only.
    Route::put('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'update'])->middleware('admin');
    Route::delete('/{job}', [\App\Http\Controllers\Api\V1\JobController::class, 'destroy'])->middleware('admin');
    Route::post('/{job}/save', [\App\Http\Controllers\Api\V1\JobController::class, 'save']);
    Route::delete('/{job}/save', [\App\Http\Controllers\Api\V1\JobController::class, 'unsave']);
    Route::post('/{job}/analyze', [\App\Http\Controllers\Api\V1\JobAnalysisController::class, 'analyze'])->middleware('throttle:api-ai');
    Route::post('/{job}/assess', [\App\Http\Controllers\Api\V1\JobAnalysisController::class, 'assess'])->middleware('throttle:api-ai');
    Route::get('/{job}/assessment', [\App\Http\Controllers\Api\V1\JobAnalysisController::class, 'assessment']);
});

// Stored eligibility evidence (authenticated, user-owned).
Route::prefix('v1/jobs/{job}/eligibility')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\EligibilityAssessmentController::class, 'latest']);
    Route::post('/', [\App\Http\Controllers\Api\V1\EligibilityAssessmentController::class, 'store']);
});
Route::prefix('v1/eligibility-assessments')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/{eligibilityAssessment}', [\App\Http\Controllers\Api\V1\EligibilityAssessmentController::class, 'show']);
});

// Database-backed RBAC administration. Every mutation is additionally
// policy-checked in the controller (Super Admin only for privileged changes).
Route::prefix('v1/admin')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/system-health', [\App\Http\Controllers\Api\V1\SystemHealthController::class, 'index'])->middleware('admin');
    Route::get('/audit-logs', [\App\Http\Controllers\Api\V1\AuditLogController::class, 'index'])->middleware('admin');
    Route::get('/system-settings', [\App\Http\Controllers\Api\V1\SystemSettingsController::class, 'index'])->middleware('admin');
    Route::put('/system-settings', [\App\Http\Controllers\Api\V1\SystemSettingsController::class, 'update'])->middleware('admin');
    Route::get('/rbac', [\App\Http\Controllers\Api\V1\RbacController::class, 'index'])->middleware('permission:roles.view');
    Route::put('/rbac/roles/{role}/permissions', [\App\Http\Controllers\Api\V1\RbacController::class, 'updateRolePermissions'])->middleware('permission:roles.update');
    Route::post('/rbac/users/{user}/roles', [\App\Http\Controllers\Api\V1\RbacController::class, 'assignRole'])->middleware('permission:roles.assign');

    Route::get('/users', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'index'])->middleware('permission:users.view');
    Route::post('/users', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'store'])->middleware('permission:users.create');
    Route::get('/users/{user}', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'show'])->middleware('permission:users.view');
    Route::patch('/users/{user}', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'update'])->middleware('permission:users.update');
    Route::post('/users/{user}/role', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'assignRole'])->middleware('permission:roles.assign');
    Route::post('/users/{user}/suspend', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'suspend'])->middleware('permission:users.suspend');
    Route::post('/users/{user}/restore', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'restore'])->middleware('permission:users.restore');
    Route::delete('/users/{user}', [\App\Http\Controllers\Api\V1\UserManagementController::class, 'destroy'])->middleware('permission:users.delete');
});

// AI provider (authenticated; admin-only for mutations).
Route::prefix('v1/ai')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/providers', [\App\Http\Controllers\Api\V1\AiController::class, 'providers'])->middleware('permission:ai.settings.view');
    Route::get('/settings', [\App\Http\Controllers\Api\V1\AiController::class, 'settings'])->middleware('permission:ai.settings.view');
    Route::get('/usage', [\App\Http\Controllers\Api\V1\AiController::class, 'usage'])->middleware('permission:ai.usage.view');
    Route::get('/models', [\App\Http\Controllers\Api\V1\AiController::class, 'models'])->middleware('permission:ai.settings.view');
    Route::put('/settings', [\App\Http\Controllers\Api\V1\AiController::class, 'updateSettings'])->middleware('permission:ai.settings.update');
    Route::post('/test', [\App\Http\Controllers\Api\V1\AiController::class, 'test'])->middleware(['permission:ai.providers.manage', 'throttle:api-ai']);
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
    Route::post('/{application}/interview-preparation', [\App\Http\Controllers\Api\V1\InterviewPreparationController::class, 'generate'])->middleware('throttle:api-ai');
    Route::patch('/{application}/interview-preparation', [\App\Http\Controllers\Api\V1\InterviewPreparationController::class, 'update']);

    Route::get('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'show']);
    Route::post('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'generate'])->middleware('throttle:api-ai');
    Route::patch('/{application}/follow-up', [\App\Http\Controllers\Api\V1\FollowUpController::class, 'update']);
});

// Application preparation (authenticated).
Route::prefix('v1/applications/{application}/preparation')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'show']);
    Route::post('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'prepare'])->middleware('throttle:api-ai');
    Route::post('/regenerate', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'regenerate'])->middleware('throttle:api-ai');
    Route::patch('/', [\App\Http\Controllers\Api\V1\ApplicationPreparationController::class, 'update']);
});

// Document export (authenticated).
Route::prefix('v1/applications/{application}/export')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/cover-letter/pdf', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'coverLetterPdf']);
    Route::get('/cover-letter/docx', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'coverLetterDocx']);
    Route::get('/resume/docx', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'resumeDocx']);
    Route::get('/resume/pdf', [\App\Http\Controllers\Api\V1\DocumentExportController::class, 'resumePdf']);
});

// Job Source Library (authenticated, user-owned).
Route::prefix('v1/job-source-library')->middleware('auth:sanctum')->group(function (): void {
    Route::get('/dashboard', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'dashboard']);
    Route::get('/', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'store']);
    Route::post('/import/preview', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'importPreview'])->middleware('throttle:api-import');
    Route::post('/import/confirm', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'importConfirm'])->middleware('throttle:api-import');
    Route::post('/import/report', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'importReport'])->middleware('throttle:api-import');
    Route::get('/template', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'template']);
    Route::get('/template/{format}', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'templateFile']);
    Route::post('/discover', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'discover'])->middleware('throttle:api-import');
    Route::post('/validate', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'validateWebsite']);
    Route::post('/discoveries/{result}/decision', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'discoveryDecision'])->middleware('throttle:api-import');
    Route::get('/{jobSource}', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'show']);
    Route::put('/{jobSource}', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'update']);
    Route::delete('/{jobSource}', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'destroy']);
    Route::post('/{jobSource}/test', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'testConnection']);
    Route::post('/{jobSource}/diagnose', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'diagnose'])->middleware('throttle:api-import');
    Route::post('/{jobSource}/analyze', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'analyzeStructure'])->middleware('throttle:api-ai');
    Route::get('/{jobSource}/adapters', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'adapters']);
    Route::post('/adapters/{adapterVersion}/approve', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'approveAdapter']);
    Route::post('/adapters/{adapterVersion}/toggle', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'toggleAdapter']);
    Route::post('/{jobSource}/integrate', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'integrate']);
    Route::post('/{jobSource}/connect', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'connect']);
    Route::post('/{jobSource}/sync', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'sync'])->middleware('throttle:api-import');
    Route::post('/{jobSource}/schedule', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'schedule']);
    Route::get('/{jobSource}/sync-runs', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'syncRuns']);
    Route::get('/{jobSource}/health', [\App\Http\Controllers\Api\V1\JobSourceLibraryController::class, 'healthChecks']);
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
    Route::post('/{savedSearch}/check', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'check']);
    Route::get('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'show']);
    Route::put('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'update']);
    Route::delete('/{savedSearch}', [\App\Http\Controllers\Api\V1\SavedSearchController::class, 'destroy']);
});

// Job sources & import (admin).
Route::prefix('v1/job-sources')->middleware(['auth:sanctum', 'permission:job-sources.view'])->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'index']);
    Route::post('/', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'store'])->middleware('permission:job-sources.create');
    Route::put('/{source}', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'update'])->middleware('permission:job-sources.update');
    Route::delete('/{source}', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'destroy'])->middleware('permission:job-sources.delete');
    Route::post('/{source}/import', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'import'])->middleware(['permission:job-sources.update', 'throttle:api-import']);
    Route::post('/{source}/import/queue', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'queueImport'])->middleware(['permission:job-sources.update', 'throttle:api-import']);
    Route::post('/{source}/retry', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'retry'])->middleware(['permission:job-sources.update', 'throttle:api-import']);
    Route::patch('/{source}/schedule', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'schedule'])->middleware('permission:job-sources.update');
    Route::get('/{source}/import-history', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'importHistory']);
});
Route::get('/v1/job-imports', [\App\Http\Controllers\Api\V1\JobSourceController::class, 'imports'])->middleware(['auth:sanctum', 'permission:job-sources.view']);

Route::prefix('v1/backups')->middleware(['auth:sanctum', 'permission:backups.view'])->group(function (): void {
    Route::get('/', [\App\Http\Controllers\Api\V1\BackupController::class, 'index']);
    Route::get('/status', [\App\Http\Controllers\Api\V1\BackupController::class, 'status']);
    Route::post('/preview', [\App\Http\Controllers\Api\V1\BackupController::class, 'preview']);
    Route::post('/prune', [\App\Http\Controllers\Api\V1\BackupController::class, 'prune'])->middleware('permission:backups.create');
    Route::post('/', [\App\Http\Controllers\Api\V1\BackupController::class, 'create'])->middleware('permission:backups.create');
    Route::post('/verify', [\App\Http\Controllers\Api\V1\BackupController::class, 'verify']);
    Route::post('/restore', [\App\Http\Controllers\Api\V1\BackupController::class, 'restore'])->middleware('permission:backups.restore');
    Route::post('/import', [\App\Http\Controllers\Api\V1\BackupController::class, 'import'])->middleware(['permission:backups.create', 'throttle:api-import']);
    Route::post('/upload-chunk', [\App\Http\Controllers\Api\V1\BackupController::class, 'uploadChunk'])->middleware(['permission:backups.create', 'throttle:api-import']);
    Route::post('/upload-complete', [\App\Http\Controllers\Api\V1\BackupController::class, 'uploadComplete'])->middleware(['permission:backups.create', 'throttle:api-import']);
    Route::get('/{backup}', [\App\Http\Controllers\Api\V1\BackupController::class, 'show']);
    Route::get('/{backup}/export', [\App\Http\Controllers\Api\V1\BackupController::class, 'export']);
    Route::get('/{backup}/download', [\App\Http\Controllers\Api\V1\BackupController::class, 'download']);
});

Route::prefix('v1/updates')->middleware(['auth:sanctum', 'permission:system.updates.manage'])->group(function (): void {
    Route::get('/status', [\App\Http\Controllers\Api\V1\UpdateController::class, 'status']);
    Route::post('/check', [\App\Http\Controllers\Api\V1\UpdateController::class, 'check']);
    Route::post('/verify', [\App\Http\Controllers\Api\V1\UpdateController::class, 'verify']);
    Route::post('/preflight', [\App\Http\Controllers\Api\V1\UpdateController::class, 'preflight']);
    Route::post('/download', [\App\Http\Controllers\Api\V1\UpdateController::class, 'download']);
    Route::post('/install', [\App\Http\Controllers\Api\V1\UpdateController::class, 'install']);
    Route::post('/rollback', [\App\Http\Controllers\Api\V1\UpdateController::class, 'rollback']);
    Route::post('/recover', [\App\Http\Controllers\Api\V1\UpdateController::class, 'recover']);
    Route::post('/upload-chunk', [\App\Http\Controllers\Api\V1\UpdateController::class, 'uploadChunk']);
    Route::post('/upload-complete', [\App\Http\Controllers\Api\V1\UpdateController::class, 'uploadComplete']);
});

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

// Read-only Gmail employer communication monitoring (Phase 6.16E).
// All routes are user-owned and Sanctum-authenticated; no send/modify capability exists.
Route::prefix('v1/email')->middleware('auth:sanctum')->group(function (): void {
    $c = \App\Http\Controllers\Api\V1\EmailMonitoringController::class;
    Route::get('/status', [$c, 'status']);
    Route::post('/oauth/authorize', [$c, 'authorize']);
    Route::post('/oauth/callback', [$c, 'callback']);
    Route::post('/connections/{connection}/disconnect', [$c, 'disconnect'])->whereNumber('connection');
    Route::post('/connections/{connection}/sync', [$c, 'sync'])->whereNumber('connection');
    Route::get('/messages', [$c, 'messages']);
    Route::get('/messages/{message}', [$c, 'message'])->whereNumber('message');
    Route::patch('/messages/{message}/classification', [$c, 'correct'])->whereNumber('message');
    Route::post('/messages/{message}/associate', [$c, 'associate'])->whereNumber('message');
    Route::post('/messages/{message}/follow-up', [$c, 'followUp'])->whereNumber('message');
});
