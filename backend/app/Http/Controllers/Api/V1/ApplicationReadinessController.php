<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\JobListing;
use App\Services\ApplicationReadinessService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ApplicationReadinessController extends Controller
{
    public function __construct(private ApplicationReadinessService $readiness) {}

    /**
     * Readiness assessment for a job. Optional application_id query param loads
     * application-specific materials and stored checklist progress.
     */
    public function showForJob(Request $request, JobListing $job): JsonResponse
    {
        $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $application = null;
        if ($request->filled('application_id')) {
            $application = Application::where('id', (int) $request->input('application_id'))
                ->where('user_id', $user->id)
                ->first();
        }

        $result = $this->readiness->assess($user, $job, $application);

        return response()->json([
            'job_id' => $job->id,
            'application_id' => $application?->id,
            'readiness' => $result,
        ]);
    }

    /**
     * Readiness assessment for an existing application (ownership enforced).
     */
    public function showForApplication(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $application->load(['jobListing.source', 'resume']);
        $result = $this->readiness->assess($user, $application->jobListing, $application);

        return response()->json([
            'application_id' => $application->id,
            'job_id' => $application->job_listing_id,
            'readiness' => $result,
        ]);
    }

    /**
     * Persist checklist progress (completed item ids) for an application.
     */
    public function updateProgress(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $data = $request->validate([
            'completed_items' => ['required', 'array'],
            'completed_items.*' => ['string', 'max:80'],
        ]);

        $prep = $this->readiness->updateProgress($application, $data['completed_items'], $request->user());

        return response()->json([
            'message' => 'Checklist progress saved.',
            'preparation' => $prep,
        ]);
    }
}
