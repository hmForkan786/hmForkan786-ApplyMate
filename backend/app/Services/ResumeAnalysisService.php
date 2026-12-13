<?php

namespace App\Services;

use App\Models\Profile;
use App\Models\Resume;
use App\Models\ResumeAnalysis;
use App\Models\User;
use App\Services\Ai\AiService;
use App\Services\Ai\DTOs\AiMessage;
use App\Services\Ai\DTOs\AiRequest;

class ResumeAnalysisService
{
    public function __construct(
        private ResumeTextExtractor $extractor,
        private AiService $ai,
    ) {}

    /**
     * Analyze a resume owned by the user.
     *
     * @throws \RuntimeException on unreadable/empty documents.
     */
    public function analyze(User $user, Resume $resume, ?string $jobDescription = null): ResumeAnalysis
    {
        if ($resume->user_id !== $user->id) {
            abort(403, 'Forbidden.');
        }

        $disk = \Illuminate\Support\Facades\Storage::disk('local');
        $absolutePath = $disk->path($resume->stored_path);

        $text = $this->extractor->extract($absolutePath, $resume->mime_type);

        if (trim($text) === '') {
            throw new \RuntimeException('Resume text could not be extracted.');
        }

        // Truncate to avoid huge prompts
        $text = mb_substr($text, 0, 12000);

        $system = 'You are a resume analysis assistant. Return ONLY valid JSON matching this schema: '
            . '{"summary":string,"strengths":string[],"skills":string[],"job_titles":string[],'
            . '"education":[{"institution":string,"degree":string,"field":string,"year":string}],'
            . '"experience":[{"company":string,"title":string,"start":string,"end":string,"description":string}],'
            . '"achievements":string[],"keywords":string[],"missing_info":string[],"improvements":string[],'
            . '"job_description_comparison":{"matched":string[],"missing":string[],"notes":string[]}}. '
            . 'Return only facts explicitly present in the resume text. Never invent education, employment, '
            . 'skills or certifications. Put anything missing or unclear in missing_info. '
            . 'Separate extracted facts from suggestions; do not include markdown or extra text.';

        $userMessage = "Resume text:\n" . $text;
        if ($jobDescription !== null && trim($jobDescription) !== '') {
            $userMessage .= "\n\nJob description for comparison:\n" . mb_substr(trim($jobDescription), 0, 8000);
        }

        $request = new AiRequest(
            messages: [
                new AiMessage('system', $system),
                new AiMessage('user', $userMessage),
            ],
            temperature: 0.2,
            maxTokens: 2048,
            jsonMode: true,
        );

        $start = microtime(true);
        $response = $this->ai->chat($request, $user->id, 'resume_analysis');
        $durationMs = (int) round((microtime(true) - $start) * 1000);

        $extracted = $this->parseJson($response->content);

        $profile = $user->profile;
        $gaps = $this->compareWithProfile($user, $extracted);
        $suggestions = $this->buildSuggestions($extracted, $profile);

        return ResumeAnalysis::create([
            'user_id' => $user->id,
            'resume_id' => $resume->id,
            'status' => 'completed',
            'generated_by_provider' => $response->provider,
            'generated_by_model' => $response->model,
            'is_mock' => $response->provider === 'mock'
                || str_contains(strtolower((string) $response->model), 'mock'),
            'extracted' => $extracted,
            'profile_gaps' => $gaps,
            'suggestions' => $suggestions,
            'duration_ms' => $durationMs,
        ]);
    }

    private function parseJson(string $content): array
    {
        $content = trim($content);
        // Strip markdown fences if present
        if (str_starts_with($content, '```')) {
            $content = preg_replace('/^```(?:json)?\s*/', '', $content);
            $content = preg_replace('/\s*```$/', '', $content);
        }

        $data = json_decode($content, true);
        if (! is_array($data)) {
            throw new \RuntimeException('AI returned invalid JSON.');
        }

        // Normalize keys with defaults
        return [
            'analysis_mode' => (string) ($data['analysis_mode'] ?? 'unknown'),
            'provider_note' => (string) ($data['provider_note'] ?? ''),
            'summary' => (string) ($data['summary'] ?? ''),
            'strengths' => array_values($data['strengths'] ?? []),
            'skills' => array_values($data['skills'] ?? []),
            'job_titles' => array_values($data['job_titles'] ?? []),
            'education' => array_values($data['education'] ?? []),
            'experience' => array_values($data['experience'] ?? []),
            'achievements' => array_values($data['achievements'] ?? []),
            'keywords' => array_values($data['keywords'] ?? []),
            'missing_info' => array_values($data['missing_info'] ?? []),
            'improvements' => array_values($data['improvements'] ?? []),
            'job_description_comparison' => is_array($data['job_description_comparison'] ?? null)
                ? [
                    'matched' => array_values($data['job_description_comparison']['matched'] ?? []),
                    'missing' => array_values($data['job_description_comparison']['missing'] ?? []),
                    'notes' => array_values($data['job_description_comparison']['notes'] ?? []),
                ]
                : ['matched' => [], 'missing' => [], 'notes' => []],
        ];
    }

    private function compareWithProfile(User $user, array $extracted): array
    {
        $gaps = [];
        $profile = $user->profile;

        if (empty($profile?->phone)) {
            $gaps[] = 'Phone number is missing from your profile.';
        }
        if (empty($profile?->location)) {
            $gaps[] = 'Location is missing from your profile.';
        }
        if (empty($profile?->country)) {
            $gaps[] = 'Country is missing from your profile.';
        }
        if (empty($profile?->summary)) {
            $gaps[] = 'Professional summary is missing from your profile.';
        }
        if (empty($user->educations()->count()) && ! empty($extracted['education'])) {
            $gaps[] = 'Education history not yet added to your profile.';
        }
        if (empty($user->experiences()->count()) && ! empty($extracted['experience'])) {
            $gaps[] = 'Work experience not yet added to your profile.';
        }

        $profileSkills = array_map('strtolower', $profile?->skills ?? []);
        $missingSkills = array_values(array_filter(
            $extracted['skills'],
            fn ($s) => ! in_array(strtolower($s), $profileSkills, true)
        ));
        if (! empty($missingSkills)) {
            $gaps[] = 'Skills from resume not in profile: ' . implode(', ', $missingSkills) . '.';
        }

        foreach ($extracted['missing_info'] as $m) {
            $gaps[] = $m;
        }

        return array_values(array_unique($gaps));
    }

    private function buildSuggestions(array $extracted, ?Profile $profile): array
    {
        $suggestions = [];
        $profileSkills = array_map('strtolower', $profile?->skills ?? []);

        foreach ($extracted['skills'] as $skill) {
            if (! in_array(strtolower($skill), $profileSkills, true)) {
                $suggestions[] = ['type' => 'skill', 'value' => $skill];
            }
        }

        if (! empty($extracted['summary']) && empty($profile?->summary)) {
            $suggestions[] = ['type' => 'summary', 'value' => $extracted['summary']];
        }

        return $suggestions;
    }

    /**
     * Apply user-approved suggestions to the profile.
     *
     * @param array $approved list of suggestion arrays.
     */
    public function applySuggestions(User $user, array $approved): void
    {
        $profile = Profile::firstOrCreate(['user_id' => $user->id]);
        $skills = $profile->skills ?? [];

        foreach ($approved as $s) {
            $type = $s['type'] ?? null;
            $value = $s['value'] ?? null;
            if (! $value) {
                continue;
            }

            if ($type === 'skill') {
                if (! in_array($value, $skills, true)) {
                    $skills[] = $value;
                }
            } elseif ($type === 'summary' && empty($profile->summary)) {
                $profile->summary = $value;
            } elseif ($type === 'profile_field') {
                $field = $s['field'] ?? null;
                if (in_array($field, ['phone', 'location', 'country'], true) && empty($profile->{$field})) {
                    $profile->{$field} = $value;
                }
            }
        }

        $profile->skills = array_values(array_unique($skills));
        $profile->save();
    }
}
