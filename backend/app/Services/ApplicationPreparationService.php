<?php

namespace App\Services;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\Profile;
use App\Models\ResumeAnalysis;
use App\Models\User;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;

class ApplicationPreparationService
{
    public function __construct(private AiService $ai) {}

    public function prepare(User $user, Application $application, string $type = 'full'): ApplicationPreparation
    {
        if ($application->user_id !== $user->id) {
            abort(403, 'Forbidden.');
        }

        $application->load(['jobListing', 'resume']);
        $job = $application->jobListing;
        $profile = $user->profile;
        $latestAnalysis = ResumeAnalysis::where('user_id', $user->id)->latest()->first();

        $prompt = $this->buildPrompt($user, $profile, $latestAnalysis, $job);

        $request = new AiRequest(
            messages: [
                new AiMessage('system', 'You are a job application assistant. Return ONLY valid JSON matching: '
                    . '{"summary":string,"skills_to_highlight":string[],"experience_bullets":string[],'
                    . '"cover_letter":string,"screening_answers":[{"question":string,"answer":string}],'
                    . '"notes":string,"missing_info":string[]}. '
                    . 'Use only candidate facts supplied in the context. Never invent work experience, education, '
                    . 'skills or certifications. Clearly separate verified facts from AI suggestions in notes. '
                    . 'The cover_letter is a reviewable draft only; list anything unverified in missing_info. '
                    . 'Mark content as AI draft.'),
                new AiMessage('user', $prompt),
            ],
            temperature: 0.3,
            maxTokens: 2048,
            jsonMode: true,
        );

        $response = $this->ai->chat($request, $user->id, 'application_preparation');

        $content = $this->parseJson($response->content);
        // Provenance is part of the draft: the UI and the user must be able to
        // tell a credential-free mock draft from a real provider result.
        $content['generated_by_provider'] = $response->provider;
        $content['generated_by_model'] = $response->model;
        $content['is_mock_draft'] = $response->provider === 'mock';

        // Preparation regeneration must not discard separately saved checklist
        // progress, which is stored under the same preparation record.
        $existing = ApplicationPreparation::where('application_id', $application->id)->first();
        $preservedChecklist = is_array($existing?->content['readiness_checklist'] ?? null)
            ? $existing->content['readiness_checklist']
            : null;
        if (is_array($preservedChecklist)) {
            $content['readiness_checklist'] = $preservedChecklist;
        }

        return ApplicationPreparation::updateOrCreate(
            ['application_id' => $application->id],
            [
                'user_id' => $user->id,
                'job_listing_id' => $job?->id,
                'type' => $type,
                'content' => $content,
            ]
        );
    }

    private function buildPrompt(User $user, ?Profile $profile, ?ResumeAnalysis $analysis, ?\App\Models\JobListing $job): string
    {
        $parts = [];
        $parts[] = 'Candidate name: ' . $user->name;
        if ($profile?->summary) {
            $parts[] = 'Profile summary: ' . $profile->summary;
        }
        if (! empty($profile?->skills)) {
            $parts[] = 'Skills: ' . implode(', ', $profile->skills);
        }
        if ($analysis?->extracted) {
            $parts[] = 'Resume skills: ' . implode(', ', $analysis->extracted['skills'] ?? []);
            if (! empty($analysis->extracted['experience'])) {
                $parts[] = 'Experience: ' . json_encode($analysis->extracted['experience']);
            }
        }
        if ($job) {
            $parts[] = 'Target job title: ' . $job->title;
            $parts[] = 'Company: ' . $job->company_name;
            $parts[] = 'Job description: ' . mb_substr($job->description, 0, 4000);
            if ($job->requirements) {
                $parts[] = 'Requirements: ' . mb_substr($job->requirements, 0, 2000);
            }
        }

        return implode("\n", $parts);
    }

    private function parseJson(string $content): array
    {
        $content = trim($content);
        if (str_starts_with($content, '```')) {
            $content = preg_replace('/^```(?:json)?\s*/', '', $content);
            $content = preg_replace('/\s*```$/', '', $content);
        }
        $data = json_decode($content, true);
        if (! is_array($data)) {
            throw new \RuntimeException('AI returned invalid JSON.');
        }

        return [
            'summary' => (string) ($data['summary'] ?? ''),
            'skills_to_highlight' => array_values($data['skills_to_highlight'] ?? []),
            'experience_bullets' => array_values($data['experience_bullets'] ?? []),
            'cover_letter' => (string) ($data['cover_letter'] ?? ''),
            'screening_answers' => array_values($data['screening_answers'] ?? []),
            'notes' => (string) ($data['notes'] ?? ''),
            'missing_info' => array_values($data['missing_info'] ?? []),
        ];
    }
}
