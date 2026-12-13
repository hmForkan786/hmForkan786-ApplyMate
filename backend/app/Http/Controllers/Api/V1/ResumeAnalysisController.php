<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Resume;
use App\Models\ResumeAnalysis;
use App\Services\ResumeAnalysisService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ResumeAnalysisController extends Controller
{
    public function __construct(private ResumeAnalysisService $service) {}

    public function analyze(Request $request): JsonResponse
    {
        $data = $request->validate([
            'resume_id' => ['required', 'integer', 'exists:resumes,id'],
            'job_description' => ['nullable', 'string', 'max:12000'],
        ]);

        $resume = Resume::findOrFail($data['resume_id']);
        if ($resume->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        try {
            $analysis = $this->service->analyze($request->user(), $resume, $data['job_description'] ?? null);
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json(['analysis' => $analysis], 201);
    }

    public function latest(Request $request): JsonResponse
    {
        $analysis = ResumeAnalysis::where('user_id', $request->user()->id)
            ->latest()
            ->first();

        return response()->json(['analysis' => $analysis]);
    }

    public function history(Request $request): JsonResponse
    {
        $analyses = ResumeAnalysis::where('user_id', $request->user()->id)
            ->latest()
            ->limit(20)
            ->get();

        return response()->json(['analyses' => $analyses]);
    }

    public function applySuggestions(Request $request): JsonResponse
    {
        $data = $request->validate([
            'suggestions' => ['required', 'array'],
            'suggestions.*.type' => ['required', 'string'],
            'suggestions.*.value' => ['required'],
        ]);

        $this->service->applySuggestions($request->user(), $data['suggestions']);

        return response()->json(['message' => 'Suggestions applied.']);
    }
}
