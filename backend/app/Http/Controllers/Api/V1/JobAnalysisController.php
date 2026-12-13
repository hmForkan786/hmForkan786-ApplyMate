<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\JobListing;
use App\Services\JobAnalysisService;
use App\Services\JobProfileAssessmentService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class JobAnalysisController extends Controller
{
    public function __construct(
        private JobAnalysisService $analysis,
        private JobProfileAssessmentService $assessment,
    ) {}

    public function analyze(Request $request, JobListing $job): JsonResponse
    {
        $data = $request->validate(['force' => ['nullable', 'boolean']]);

        return response()->json($this->analysis->analyze(
            $request->user(),
            $job,
            (bool) ($data['force'] ?? false),
        ));
    }

    public function assess(Request $request, JobListing $job): JsonResponse
    {
        $latest = \App\Models\JobAnalysis::where('user_id', $request->user()->id)
            ->where('job_listing_id', $job->id)->latest()->first();
        $analysis = $latest?->analysis ?? [];

        return response()->json($this->assessment->assess($request->user(), $job, $analysis));
    }

    public function assessment(Request $request, JobListing $job): JsonResponse
    {
        $record = $this->assessment->latest($request->user(), $job);
        if ($record === null) {
            return response()->json(['message' => 'No assessment found.'], 404);
        }

        return response()->json(['data' => $record]);
    }
}
