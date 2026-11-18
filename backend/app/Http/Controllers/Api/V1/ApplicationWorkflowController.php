<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\JobListing;
use App\Services\ApplicationWorkflowService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ApplicationWorkflowController extends Controller
{
    public function __construct(private ApplicationWorkflowService $workflow) {}

    /**
     * Unified application workflow summary for a job (optional application_id).
     */
    public function show(Request $request, JobListing $job): JsonResponse
    {
        $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);

        $application = null;
        if ($request->filled('application_id')) {
            $application = Application::where('id', (int) $request->input('application_id'))
                ->where('user_id', $user->id)
                ->first();
        } else {
            $application = Application::where('user_id', $user->id)
                ->where('job_listing_id', $job->id)
                ->first();
        }

        $result = $this->workflow->summarize($user, $job, $application);

        return response()->json([
            'workflow' => $result,
        ]);
    }

    /**
     * Workflow summary for an existing application (ownership enforced).
     */
    public function showForApplication(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $user = $request->user()->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $application->load(['jobListing.source', 'resume']);

        $result = $this->workflow->summarize($user, $application->jobListing, $application);

        return response()->json([
            'workflow' => $result,
        ]);
    }
}
