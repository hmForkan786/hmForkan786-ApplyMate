<?php

namespace App\Services\Email;

use App\Models\Application;
use App\Models\EmailMessage;
use App\Models\User;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;
use RuntimeException;

/**
 * Generates a reviewable follow-up draft only.
 *
 * The AI is given only information already present in ApplyMate and is told
 * never to invent qualifications, experience or facts. Nothing is sent.
 */
class EmailFollowUpService
{
    public function __construct(private AiService $ai)
    {
    }

    /**
     * @return array{subject:string,body:string,missing_information:array<int,string>,draft_only:bool}
     */
    public function generate(User $user, Application $application, ?EmailMessage $message): array
    {
        if ($application->user_id !== $user->id) {
            throw new RuntimeException('Forbidden.');
        }

        $application->loadMissing('jobListing');
        $job = $application->jobListing;
        $profile = $user->profile;

        $context = [
            'Candidate name: ' . $user->name,
            'Job title: ' . (string) ($job?->title ?? 'N/A'),
            'Company: ' . (string) ($job?->company_name ?? 'N/A'),
            'Application status: ' . (string) $application->status,
            'Known skills: ' . implode(', ', is_array($profile?->skills) ? $profile->skills : []),
        ];
        if ($message !== null) {
            $context[] = 'Employer subject: ' . (string) ($message->subject ?? '');
            $context[] = 'Employer snippet: ' . (string) ($message->snippet ?? '');
        }
        $context[] = 'If any information is missing, list it under missing_information. Never invent facts.';

        $request = new AiRequest(
            messages: [
                new AiMessage('system', 'You draft polite follow-up messages. Return ONLY valid JSON: '
                    . '{"subject":string,"body":string,"missing_information":string[]}. '
                    . 'Draft only; never send. Never invent qualifications, employment history, '
                    . 'education, certifications or personal information.'),
                new AiMessage('user', implode("\n", $context)),
            ],
            temperature: 0.3,
            maxTokens: 1024,
            jsonMode: true,
        );

        $response = $this->ai->chat($request, $user->id, 'email_follow_up_draft');
        $content = trim($response->content);
        if (str_starts_with($content, '```')) {
            $content = preg_replace('/^```(?:json)?\s*/', '', $content) ?? $content;
            $content = preg_replace('/\s*```$/', '', $content) ?? $content;
        }
        $data = json_decode($content, true);
        if (! is_array($data)) {
            throw new RuntimeException('AI returned invalid JSON for the follow-up draft.');
        }

        return [
            'subject' => (string) ($data['subject'] ?? ''),
            'body' => (string) ($data['body'] ?? ''),
            'missing_information' => array_values(array_filter(
                is_array($data['missing_information'] ?? null) ? $data['missing_information'] : [],
                'is_string'
            )),
            'draft_only' => true,
        ];
    }
}
