<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\InterviewPreparation;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class InterviewPreparationController extends Controller
{
    public function __construct(private AiService $ai) {}

    private function authorizeApp(Request $request, Application $application): void
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }
    }

    public function show(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);
        $prep = InterviewPreparation::where('application_id', $application->id)->first();

        return response()->json(['preparation' => $prep]);
    }

    public function generate(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);
        $application->load(['jobListing', 'resume']);

        $job = $application->jobListing;
        $user = $request->user();
        $profile = $user->profile;

        $prompt = 'Candidate: ' . $user->name . "\n"
            . 'Profile summary: ' . ($profile?->summary ?? 'N/A') . "\n"
            . 'Skills: ' . implode(', ', $profile?->skills ?? []) . "\n"
            . 'Job title: ' . ($job?->title ?? 'N/A') . "\n"
            . 'Company: ' . ($job?->company_name ?? 'N/A') . "\n"
            . 'Job description: ' . mb_substr($job?->description ?? '', 0, 3000) . "\n"
            . 'Requirements: ' . mb_substr($job?->requirements ?? '', 0, 1500);

        $requestAi = new AiRequest(
            messages: [
                new AiMessage('system', 'You are an interview coach. Return ONLY valid JSON: '
                    . '{"behavioral":string[],"technical":string[],"questions":[{"question":string,"category":string,"suggested_answer":string}],'
                    . '"missing_info":string[]}. Never invent experience. Label answers as drafts.'),
                new AiMessage('user', $prompt),
            ],
            temperature: 0.3,
            maxTokens: 2048,
            jsonMode: true,
        );

        $response = $this->ai->chat($requestAi, $user->id, 'interview_preparation');

        $content = trim($response->content);
        if (str_starts_with($content, '```')) {
            $content = preg_replace('/^```(?:json)?\s*/', '', $content);
            $content = preg_replace('/\s*```$/', '', $content);
        }
        $data = json_decode($content, true);
        if (! is_array($data)) {
            return response()->json(['message' => 'AI returned invalid JSON.'], 422);
        }

        $prep = InterviewPreparation::updateOrCreate(
            ['application_id' => $application->id],
            [
                'user_id' => $user->id,
                'content' => $data,
            ]
        );

        return response()->json(['preparation' => $prep], 201);
    }

    public function update(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);

        $prep = InterviewPreparation::where('application_id', $application->id)->firstOrFail();

        $data = $request->validate([
            'notes' => ['nullable', 'string'],
            'content' => ['nullable', 'array'],
        ]);

        if (array_key_exists('notes', $data)) {
            $prep->notes = $data['notes'];
        }
        if (array_key_exists('content', $data)) {
            $prep->content = $data['content'];
        }
        $prep->save();

        return response()->json(['preparation' => $prep->fresh()]);
    }
}
