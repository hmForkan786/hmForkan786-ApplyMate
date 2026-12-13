<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\FollowUpDraft;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class FollowUpController extends Controller
{
    public function __construct(private AiService $ai) {}

    private function authorizeApp(Request $request, Application $application): void
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }
    }

    /**
     * Follow-up records are drafts only. There is no send endpoint and no
     * delivery state; expose that explicitly so a saved draft is never
     * mistaken for a sent e-mail.
     *
     * @return array<string,mixed>|null
     */
    private function draftState(?FollowUpDraft $draft): ?array
    {
        if ($draft === null) {
            return null;
        }

        return array_merge($draft->toArray(), [
            'status' => 'saved_draft',
            'draft_only' => true,
            'sent_at' => null,
        ]);
    }

    public function show(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);
        $draft = FollowUpDraft::where('application_id', $application->id)->first();

        return response()->json(['draft' => $this->draftState($draft)]);
    }

    public function generate(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);
        $application->load('jobListing');
        $job = $application->jobListing;
        $user = $request->user();

        $prompt = 'Candidate: ' . $user->name . "\n"
            . 'Job: ' . ($job?->title ?? 'N/A') . ' at ' . ($job?->company_name ?? 'N/A') . "\n"
            . 'Application status: ' . $application->status . "\n"
            . 'Applied date: ' . ($application->applied_date ?? 'N/A');

        $requestAi = new AiRequest(
            messages: [
                new AiMessage('system', 'You are a professional email writer. Return ONLY valid JSON: '
                    . '{"subject":string,"body":string}. Draft only; do not send.'),
                new AiMessage('user', $prompt),
            ],
            temperature: 0.4,
            maxTokens: 1024,
            jsonMode: true,
        );

        $response = $this->ai->chat($requestAi, $user->id, 'follow_up_draft');

        $content = trim($response->content);
        if (str_starts_with($content, '```')) {
            $content = preg_replace('/^```(?:json)?\s*/', '', $content);
            $content = preg_replace('/\s*```$/', '', $content);
        }
        $data = json_decode($content, true);
        if (! is_array($data)) {
            return response()->json(['message' => 'AI returned invalid JSON.'], 422);
        }

        $draft = FollowUpDraft::updateOrCreate(
            ['application_id' => $application->id],
            [
                'user_id' => $user->id,
                'subject' => (string) ($data['subject'] ?? ''),
                'body' => (string) ($data['body'] ?? ''),
            ]
        );

        return response()->json(['draft' => $this->draftState($draft->fresh())], 201);
    }

    public function update(Request $request, Application $application): JsonResponse
    {
        $this->authorizeApp($request, $application);

        $draft = FollowUpDraft::where('application_id', $application->id)->firstOrFail();

        $data = $request->validate([
            'subject' => ['nullable', 'string', 'max:255'],
            'body' => ['nullable', 'string'],
        ]);

        $draft->update($data);

        return response()->json(['draft' => $this->draftState($draft->fresh())]);
    }
}
