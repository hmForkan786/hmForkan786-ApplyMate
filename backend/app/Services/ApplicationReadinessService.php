<?php

namespace App\Services;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Models\JobListing;
use App\Models\Profile;
use App\Models\Resume;
use App\Models\ResumeAnalysis;
use App\Models\User;

/**
 * Deterministic application readiness assessment.
 *
 * Reuses existing profile/resume/eligibility/application-preparation data to
 * produce a readiness status and actionable checklist. No paid AI calls, no
 * fabricated requirements/documents, and no readiness guarantees.
 */
class ApplicationReadinessService
{
    public function __construct(
        private JobMatchingService $matcher,
    ) {}

    /**
     * @return array<string,mixed>
     */
    public function assess(User $user, JobListing $job, ?Application $application = null): array
    {
        $user->loadMissing(['profile', 'educations', 'experiences', 'resumes']);
        $profile = $user->profile;
        $job->loadMissing('source');
        $latestAnalysis = ResumeAnalysis::where('user_id', $user->id)->latest()->first();
        $match = $this->matcher->score($job, $user, $profile);
        $eligibility = $match['eligibility_assessment'] ?? [];

        $resume = $application?->resume ?? $user->resumes()->latest()->first();
        $coverLetter = trim((string) ($application?->cover_letter ?? ''));
        $hasPrep = $application
            ? ApplicationPreparation::where('application_id', $application->id)->exists()
            : false;

        // Stored progress (completed item ids) when an application context exists.
        $storedCompleted = [];
        if ($application) {
            $prep = ApplicationPreparation::where('application_id', $application->id)->first();
            $storedCompleted = is_array($prep?->content['readiness_checklist']['completed'] ?? null)
                ? $prep->content['readiness_checklist']['completed']
                : [];
        }

        $items = [];
        $add = function (array $item) use (&$items, $storedCompleted): void {
            $id = $item['id'];
            $item['completed'] = array_key_exists($id, array_flip($storedCompleted)) || (bool) ($item['completed'] ?? false);
            $items[] = $item;
        };

        // 1. Profile completeness
        $profileFields = [
            'name' => $user->name !== '',
            'phone' => ! empty($profile?->phone),
            'location' => ! empty($profile?->location),
            'country' => ! empty($profile?->country),
            'summary' => ! empty($profile?->summary),
            'skills' => ! empty($profile?->skills),
        ];
        $profileComplete = ! in_array(false, array_values($profileFields), true);
        $missingProfile = array_keys(array_filter($profileFields, fn ($v) => ! $v));
        $add([
            'id' => 'profile_completeness',
            'label' => 'Complete your profile (name, phone, location, country, summary, skills)',
            'status' => $profileComplete ? 'met' : 'missing',
            'source' => $profileComplete ? 'confirmed' : 'unknown',
            'evidence' => $profileComplete
                ? ['All core profile fields are present.']
                : ['Missing profile fields: ' . implode(', ', $missingProfile) . '.'],
            'reason' => $profileComplete
                ? 'Profile appears complete.'
                : 'Complete missing profile fields to strengthen applications.',
            'completed' => $profileComplete,
            'action_link' => '/profile',
        ]);

        // 2. Resume availability
        $hasResume = $resume instanceof Resume;
        $add([
            'id' => 'resume_available',
            'label' => 'Have a resume available',
            'status' => $hasResume ? 'met' : 'missing',
            'source' => $hasResume ? 'confirmed' : 'unknown',
            'evidence' => $hasResume
                ? ['Resume on file: ' . ($resume->original_name ?? 'resume') . '.']
                : ['No resume found in your account.'],
            'reason' => $hasResume
                ? 'A resume is available for this application.'
                : 'Upload a resume before applying.',
            'completed' => $hasResume,
            'action_link' => '/profile',
        ]);

        // 3. Resume analysis / relevant content
        $hasAnalysis = $latestAnalysis !== null;
        $analysisSkills = is_array($latestAnalysis?->extracted['skills'] ?? null) ? $latestAnalysis->extracted['skills'] : [];
        $add([
            'id' => 'resume_analysis',
            'label' => 'Run resume analysis for skill extraction',
            'status' => $hasAnalysis ? 'met' : 'unknown',
            'source' => $hasAnalysis ? 'confirmed' : 'unknown',
            'evidence' => $hasAnalysis
                ? ['Latest resume analysis found' . (! empty($analysisSkills) ? ' with ' . count($analysisSkills) . ' extracted skills.' : '.') . '']
                : ['No resume analysis found.'],
            'reason' => $hasAnalysis
                ? 'Resume analysis available to improve matching and preparation.'
                : 'Run resume analysis to extract skills and improve matching.',
            'completed' => $hasAnalysis,
            'action_link' => '/profile',
        ]);

        // 4. Cover letter prepared
        $hasCoverLetter = $coverLetter !== '' || $hasPrep;
        $add([
            'id' => 'cover_letter',
            'label' => 'Prepare a cover letter',
            'status' => $hasCoverLetter ? 'met' : 'missing',
            'source' => $hasCoverLetter ? 'confirmed' : 'unknown',
            'evidence' => $hasCoverLetter
                ? ['Cover letter text or AI preparation exists.']
                : ['No cover letter or preparation found.'],
            'reason' => $hasCoverLetter
                ? 'Cover letter material is available.'
                : 'Generate or write a cover letter before applying.',
            'completed' => $hasCoverLetter,
            'action_link' => $application ? "/applications" : null,
        ]);

        // 5. Eligibility-based required skills
        $reqItem = $this->findCategory($eligibility, 'required_skills');
        $reqStatus = $reqItem['status'] ?? 'unknown';
        $add([
            'id' => 'required_skills',
            'label' => 'Meet required skills',
            'status' => $reqStatus === 'met' ? 'met' : ($reqStatus === 'missing' ? 'missing' : 'unknown'),
            'source' => $reqItem['source'] ?? 'unknown',
            'evidence' => $reqItem['evidence'] ?? ['No required-skills evidence available.'],
            'reason' => $reqItem['notes'][0] ?? 'Review required skills against your profile/resume.',
            'completed' => $reqStatus === 'met',
            'action_link' => '/profile',
        ]);

        // 6. Education evidence
        $eduItem = $this->findCategory($eligibility, 'education');
        $eduStatus = $eduItem['status'] ?? 'unknown';
        $add([
            'id' => 'education',
            'label' => 'Education requirements',
            'status' => $eduStatus === 'met' ? 'met' : ($eduStatus === 'missing' ? 'missing' : 'unknown'),
            'source' => $eduItem['source'] ?? 'unknown',
            'evidence' => $eduItem['evidence'] ?? ['No education requirement evidence available.'],
            'reason' => $eduItem['notes'][0] ?? 'Verify education against the listing.',
            'completed' => $eduStatus === 'met',
            'action_link' => '/profile',
        ]);

        // 7. Experience evidence
        $expItem = $this->findCategory($eligibility, 'experience');
        $expStatus = $expItem['status'] ?? 'unknown';
        $add([
            'id' => 'experience',
            'label' => 'Experience requirements',
            'status' => $expStatus === 'met' ? 'met' : ($expStatus === 'missing' ? 'missing' : 'unknown'),
            'source' => $expItem['source'] ?? 'unknown',
            'evidence' => $expItem['evidence'] ?? ['No experience requirement evidence available.'],
            'reason' => $expItem['notes'][0] ?? 'Verify experience against the listing.',
            'completed' => $expStatus === 'met',
            'action_link' => '/profile',
        ]);

        // 8. Language evidence
        $langItem = $this->findCategory($eligibility, 'language');
        $langStatus = $langItem['status'] ?? 'unknown';
        $add([
            'id' => 'language',
            'label' => 'Language requirements',
            'status' => $langStatus === 'met' ? 'met' : ($langStatus === 'missing' ? 'missing' : 'unknown'),
            'source' => $langItem['source'] ?? 'unknown',
            'evidence' => $langItem['evidence'] ?? ['No language requirement evidence available.'],
            'reason' => $langItem['notes'][0] ?? 'Verify language proficiency against the listing.',
            'completed' => $langStatus === 'met',
            'action_link' => null,
        ]);

        // 9. Work authorization / location
        $workItem = $this->findCategory($eligibility, 'work_authorization_location');
        $workStatus = $workItem['status'] ?? 'unknown';
        $add([
            'id' => 'work_authorization_location',
            'label' => 'Work authorization / location eligibility',
            'status' => $workStatus === 'met' ? 'met' : ($workStatus === 'potential_blocker' ? 'potential_blocker' : ($workStatus === 'missing' ? 'missing' : 'unknown')),
            'source' => $workItem['source'] ?? 'unknown',
            'evidence' => $workItem['evidence'] ?? ['No location/work-authorization evidence available.'],
            'reason' => $workItem['notes'][0] ?? 'Verify location and work authorization requirements.',
            'completed' => $workStatus === 'met',
            'action_link' => null,
        ]);

        // 10. Sponsorship
        $sponItem = $this->findCategory($eligibility, 'sponsorship');
        $sponStatus = $sponItem['status'] ?? 'unknown';
        $add([
            'id' => 'sponsorship',
            'label' => 'Sponsorship availability',
            'status' => $sponStatus === 'met' ? 'met' : ($sponStatus === 'potential_blocker' ? 'potential_blocker' : ($sponStatus === 'missing' ? 'missing' : 'unknown')),
            'source' => $sponItem['source'] ?? 'unknown',
            'evidence' => $sponItem['evidence'] ?? ['No sponsorship evidence available.'],
            'reason' => $sponItem['notes'][0] ?? 'Verify sponsorship with the employer.',
            'completed' => $sponStatus === 'met',
            'action_link' => null,
        ]);

        // 11. Required documents explicitly mentioned in job description (deterministic extraction)
        $docRequirements = $this->extractDocumentRequirements($job);
        if (! empty($docRequirements)) {
            foreach ($docRequirements as $doc) {
                $add([
                    'id' => 'document_' . $doc['key'],
                    'label' => 'Provide ' . $doc['label'],
                    'status' => 'unknown',
                    'source' => 'confirmed',
                    'evidence' => ['Job description explicitly mentions: ' . $doc['phrase'] . '.'],
                    'reason' => 'The listing explicitly requests this document/material; prepare it before applying.',
                    'completed' => false,
                    'action_link' => null,
                ]);
            }
        } else {
            $add([
                'id' => 'documents_general',
                'label' => 'Prepare any required documents/materials',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit document/material requirements detected in the listing.'],
                'reason' => 'Review the listing for any unstated document requirements.',
                'completed' => false,
                'action_link' => null,
            ]);
        }

        // 12. Unknown/unverified requirements (eligibility items marked unknown)
        $unknownItems = array_values(array_filter($eligibility, fn ($e) => ($e['status'] ?? '') === 'unknown'));
        if (! empty($unknownItems)) {
            $add([
                'id' => 'verify_unknown_requirements',
                'label' => 'Verify unknown / unverified requirements',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => array_map(fn ($e) => ($e['label'] ?? 'Requirement') . ' has insufficient evidence.', $unknownItems),
                'reason' => 'Some requirements could not be confirmed from available evidence; verify directly with the employer.',
                'completed' => false,
                'action_link' => null,
            ]);
        }

        // Determine readiness status. "missing" required core items imply needs_preparation.
        // "unknown" required core items (e.g. no required skills specified) do not by themselves
        // force needs_preparation when no concrete gap is evidenced.
        $requiredCore = ['profile_completeness', 'resume_available', 'required_skills'];
        $missingRequired = [];
        foreach ($items as $it) {
            if (in_array($it['id'], $requiredCore, true) && ($it['status'] ?? '') === 'missing') {
                // When there is no profile/resume data at all, absence is "unknown" not a concrete gap.
                if (in_array($it['id'], ['profile_completeness', 'resume_available'], true) && ! $profile && ! $user->resumes()->exists()) {
                    continue;
                }
                $missingRequired[] = $it['id'];
            }
        }
        $hasPotentialBlocker = count(array_filter($items, fn ($i) => ($i['status'] ?? '') === 'potential_blocker')) > 0;
        $hasMissing = count(array_filter($items, fn ($i) => ($i['status'] ?? '') === 'missing')) > 0;
        // Only "significant" unknowns (a requirement was evidenced/detected but could not be
        // verified) affect readiness status. Purely informational unknowns (no explicit
        // requirement detected) do not downgrade an otherwise ready application.
        $hasUnknown = count(array_filter($items, fn ($i) => ($i['status'] ?? '') === 'unknown' && ($i['source'] ?? 'unknown') !== 'unknown')) > 0;

        if (empty($missingRequired) && ! $hasMissing && ! $hasPotentialBlocker && ! $hasUnknown) {
            $status = 'ready';
        } elseif (empty($missingRequired) && ! $hasPotentialBlocker && ($hasMissing || $hasUnknown)) {
            $status = 'ready_with_warnings';
        } elseif (! empty($missingRequired) || $hasPotentialBlocker) {
            $status = 'needs_preparation';
        } else {
            $status = 'unknown_insufficient_evidence';
        }

        // If there is no profile and no resume at all and no concrete required-skill
        // gap was evidenced, we cannot determine readiness -> unknown/insufficient.
        $reqItem = $this->findCategory($eligibility, 'required_skills');
        $reqStatus = $reqItem['status'] ?? 'unknown';
        if (! $profile && ! $user->resumes()->exists() && $reqStatus === 'unknown' && empty($missingRequired)) {
            $status = 'unknown_insufficient_evidence';
        }

        $completedCount = count(array_filter($items, fn ($i) => ! empty($i['completed'])));
        $totalCount = count($items);

        return [
            'readiness_status' => $status,
            'readiness_label' => $this->statusLabel($status),
            'summary' => $this->statusSummary($status, $completedCount, $totalCount),
            'completed_count' => $completedCount,
            'total_count' => $totalCount,
            'checklist' => $items,
            'eligibility_assessment' => $eligibility,
            'match_score' => $match['score'] ?? 0,
            'disclaimer' => 'Readiness reflects preparation completeness only; it does not guarantee eligibility, acceptance, or hiring outcomes.',
        ];
    }

    /**
     * Persist completed checklist item ids for an application.
     *
     * @param array<int,string> $completedIds
     */
    public function updateProgress(Application $application, array $completedIds, User $user): ApplicationPreparation
    {
        if ($application->user_id !== $user->id) {
            abort(403, 'Forbidden.');
        }

        $prep = ApplicationPreparation::firstOrNew(['application_id' => $application->id]);
        $prep->user_id = $user->id;
        $prep->job_listing_id = $application->job_listing_id;
        $prep->type = $prep->type ?? 'full';
        $content = is_array($prep->content) ? $prep->content : [];
        $content['readiness_checklist'] = [
            'completed' => array_values(array_unique($completedIds)),
            'updated_at' => now()->toISOString(),
        ];
        $prep->content = $content;
        $prep->save();

        return $prep->fresh();
    }

    /**
     * @return array<int,array{key:string,label:string,phrase:string}>
     */
    private function extractDocumentRequirements(JobListing $job): array
    {
        $text = strtolower(implode(' ', array_filter([
            (string) $job->title,
            (string) $job->description,
            (string) $job->requirements,
        ])));
        $candidates = [
            'cover_letter' => ['cover letter', 'covering letter'],
            'resume' => ['resume', 'cv', 'curriculum vitae'],
            'portfolio' => ['portfolio'],
            'transcript' => ['transcript', 'academic record'],
            'references' => ['references', 'reference letter', 'letter of recommendation'],
            'writing_sample' => ['writing sample'],
            'certificate' => ['certificate', 'certification'],
        ];
        $found = [];
        foreach ($candidates as $key => $phrases) {
            foreach ($phrases as $phrase) {
                if (str_contains($text, $phrase)) {
                    $found[] = [
                        'key' => $key,
                        'label' => str_replace('_', ' ', $key),
                        'phrase' => $phrase,
                    ];
                    break;
                }
            }
        }

        // Deduplicate by key.
        $unique = [];
        foreach ($found as $f) {
            $unique[$f['key']] = $f;
        }

        return array_values($unique);
    }

    private function findCategory(array $eligibility, string $category): ?array
    {
        foreach ($eligibility as $item) {
            if (($item['category'] ?? null) === $category) {
                return $item;
            }
        }
        return null;
    }

    private function statusLabel(string $status): string
    {
        return match ($status) {
            'ready' => 'Ready',
            'ready_with_warnings' => 'Ready with warnings',
            'needs_preparation' => 'Needs preparation',
            default => 'Unknown / insufficient evidence',
        };
    }

    private function statusSummary(string $status, int $completed, int $total): string
    {
        return match ($status) {
            'ready' => "All {$total} readiness checks look complete.",
            'ready_with_warnings' => "{$completed} of {$total} checks complete, with warnings to review.",
            'needs_preparation' => "{$completed} of {$total} checks complete; preparation needed before applying.",
            default => "Insufficient evidence to determine readiness ({$completed}/{$total} checks).",
        };
    }
}
