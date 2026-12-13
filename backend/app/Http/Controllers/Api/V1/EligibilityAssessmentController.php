<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\EligibilityAssessment;
use App\Models\JobListing;
use App\Models\Resume;
use App\Services\EligibilityAssessmentService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class EligibilityAssessmentController extends Controller
{
    public function __construct(private EligibilityAssessmentService $service) {}

    public function store(Request $request, JobListing $job): JsonResponse
    {
        $data = $request->validate([
            'resume_id' => ['required', 'integer', 'exists:resumes,id'],
        ]);

        $resume = Resume::findOrFail($data['resume_id']);
        if ($resume->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        try {
            $assessment = $this->service->assessAndStore($request->user(), $job, $resume);
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json([
            'eligibility_assessment' => $assessment->fresh()->load(['resume', 'resumeAnalysis']),
        ], 201);
    }

    public function latest(Request $request, JobListing $job): JsonResponse
    {
        $assessment = EligibilityAssessment::where('user_id', $request->user()->id)
            ->where('job_listing_id', $job->id)
            ->with(['resume', 'resumeAnalysis'])
            ->latest()
            ->first();

        if ($assessment === null) {
            return response()->json(['message' => 'No stored eligibility assessment for this job.'], 404);
        }

        return response()->json(['eligibility_assessment' => $assessment]);
    }

    public function show(Request $request, EligibilityAssessment $eligibilityAssessment): JsonResponse
    {
        if ($eligibilityAssessment->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        return response()->json([
            'eligibility_assessment' => $eligibilityAssessment->load(['resume', 'resumeAnalysis']),
        ]);
    }
}
