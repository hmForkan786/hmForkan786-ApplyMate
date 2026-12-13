<?php

namespace App\Services;

use App\Models\JobListing;
use App\Models\Profile;
use App\Models\ResumeAnalysis;
use App\Models\User;

class JobMatchingService
{
    /**
     * Score a single job for a user.
     *
     * @return array{score:int,matched_skills:list<string>,missing_skills:list<string>,preferred_matched:list<string>,explanation:list<string>,warnings:list<string>,sponsorship:string,eligibility:string}
     */
    public function score(JobListing $job, User $user, ?Profile $profile, ?ResumeAnalysis $analysisOverride = null): array
    {
        // Gather user skills from profile + the selected resume analysis, normalized.
        $profileSkills = $profile?->skills ?? [];
        $latestAnalysis = $analysisOverride
            ?? ResumeAnalysis::where('user_id', $user->id)->latest()->first();
        $analysisSkills = $latestAnalysis?->extracted['skills'] ?? [];

        $userSkillsOriginal = array_values(array_unique(array_filter(array_merge($profileSkills, $analysisSkills))));
        $userSkills = array_values(array_unique(array_filter(array_map(
            fn ($s) => strtolower(trim((string) $s)),
            $userSkillsOriginal
        ))));

        $jobText = strtolower(implode(' ', array_filter([
            $job->title,
            $job->description,
            $job->requirements,
            $job->company_name,
            $job->location,
            $job->country,
        ])));

        // Required/preferred skills: explicit columns or extracted from text.
        $requiredOriginal = $job->required_skills ?? [];
        $preferredOriginal = $job->preferred_skills ?? [];

        if (empty($requiredOriginal) && empty($preferredOriginal)) {
            $candidates = [];
            foreach (preg_split('/[,;\n]/', (string) ($job->requirements ?? '')) as $token) {
                $token = trim($token, " \t\n\r\0\x0B.");
                if ($token !== '' && strlen($token) <= 40) {
                    $candidates[] = $token;
                }
            }
            $vocabOriginal = Profile::query()
                ->whereNotNull('skills')
                ->pluck('skills')
                ->flatten()
                ->map(fn ($s) => trim((string) $s))
                ->filter()
                ->unique()
                ->values()
                ->all();
            foreach ($vocabOriginal as $v) {
                if (str_contains($jobText, strtolower($v)) && ! in_array($v, $candidates, true)) {
                    $candidates[] = $v;
                }
            }
            $requiredOriginal = $candidates;
        }

        $normalize = fn ($s) => $this->normalizeSkill((string) $s);
        $userSkillsNorm = array_values(array_unique(array_filter(array_map($normalize, $userSkillsOriginal))));
        $userSkills = $userSkillsNorm;

        $requiredLower = array_values(array_unique(array_filter(array_map($normalize, $requiredOriginal))));
        $preferredLower = array_values(array_unique(array_filter(array_map($normalize, $preferredOriginal))));

        // 1. Skills (40 pts): required 70%, preferred 30%.
        $requiredMatched = array_values(array_intersect($requiredLower, $userSkills));
        $requiredMissing = array_values(array_diff($requiredLower, $userSkills));
        $preferredMatched = array_values(array_intersect($preferredLower, $userSkills));

        $requiredScore = count($requiredLower) > 0
            ? (count($requiredMatched) / count($requiredLower)) * 28
            : 28;
        $preferredScore = count($preferredLower) > 0
            ? (count($preferredMatched) / count($preferredLower)) * 12
            : 0;
        $skillScore = (int) round($requiredScore + $preferredScore);
        $skillScore = max(0, min(40, $skillScore));

        $matchedSkills = array_values(array_filter(
            $requiredOriginal,
            fn ($s) => in_array($this->normalizeSkill((string) $s), $requiredMatched, true)
        ));
        foreach ($preferredOriginal as $ps) {
            if (in_array($this->normalizeSkill((string) $ps), $preferredMatched, true)) {
                foreach ($userSkillsOriginal as $us) {
                    if ($this->normalizeSkill((string) $us) === $this->normalizeSkill((string) $ps)) {
                        $matchedSkills[] = $us;
                    }
                }
            }
        }
        $matchedSkills = array_values(array_unique($matchedSkills));

        $missingOriginal = array_values(array_filter(
            $requiredOriginal,
            fn ($s) => in_array($this->normalizeSkill((string) $s), $requiredMissing, true)
        ));

        $explanation = [];
        if (count($requiredMatched) > 0) {
            $explanation[] = sprintf('Matched %d of %d required skills.', count($requiredMatched), count($requiredLower));
        }
        if (! empty($missingOriginal)) {
            $explanation[] = 'Missing required skills: ' . implode(', ', $missingOriginal) . '.';
        }
        if (count($preferredMatched) > 0) {
            $explanation[] = sprintf('Matched %d of %d preferred skills.', count($preferredMatched), count($preferredLower));
        }
        if (empty($userSkills)) {
            $explanation[] = 'Add skills to your profile to improve matching.';
        }

        // 2. Title/keyword relevance (20 pts)
        $userTokens = array_unique(array_merge(
            $userSkills,
            $this->tokens($profile?->summary ?? '')
        ));
        // Include resume analysis keywords/job titles
        if ($latestAnalysis) {
            foreach (($latestAnalysis->extracted['keywords'] ?? []) as $k) {
                $userTokens[] = strtolower(trim((string) $k));
            }
            foreach (($latestAnalysis->extracted['job_titles'] ?? []) as $t) {
                foreach ($this->tokens((string) $t) as $tok) {
                    $userTokens[] = $tok;
                }
            }
        }
        $userTokens = array_values(array_unique($userTokens));
        $titleTokens = $this->tokens($job->title);
        $titleOverlap = count(array_intersect($titleTokens, $userTokens));
        $titleScore = count($titleTokens) > 0
            ? (int) round(min(1, $titleOverlap / max(1, count($titleTokens))) * 20)
            : 0;
        if ($titleScore > 0) {
            $explanation[] = 'Job title aligns with your profile keywords.';
        }

        // 3. Location / country (10 pts)
        $locationScore = 0;
        $userCountry = strtolower(trim((string) ($profile?->country ?? '')));
        $userLocation = strtolower(trim((string) ($profile?->location ?? '')));
        $jobCountry = strtolower(trim((string) ($job->country ?? '')));
        $jobLocation = strtolower(trim((string) ($job->location ?? '')));
        if ($userCountry && $jobCountry && $userCountry === $jobCountry) {
            $locationScore = 10;
            $explanation[] = 'Location matches your country preference.';
        } elseif ($userLocation && $jobLocation && (str_contains($jobLocation, $userLocation) || str_contains($userLocation, $jobLocation))) {
            $locationScore = 8;
            $explanation[] = 'Location is close to your preference.';
        } elseif ($job->remote_type === 'remote') {
            $locationScore = 5;
            $explanation[] = 'Remote role — location flexible.';
        }

        // 4. Remote availability (5 pts)
        $remoteScore = in_array($job->remote_type, ['remote', 'hybrid'], true) ? 5 : 0;

        // 5. Employment type (5 pts)
        $employmentScore = $job->employment_type ? 5 : 0;

        // 6. Sponsorship (10 pts) — never falsely confirm
        $sponsorshipScore = 0;
        $crossBorder = $userCountry && $jobCountry && $userCountry !== $jobCountry;
        if ($job->sponsorship_status === 'supported') {
            $sponsorshipScore = 10;
        } elseif ($job->sponsorship_status === 'unknown') {
            $sponsorshipScore = $crossBorder ? 5 : 8;
        } else {
            $sponsorshipScore = 0;
        }

        // 7. Education / experience (10 pts)
        $eduExpScore = 0;
        $reqText = strtolower((string) ($job->requirements ?? ''));
        if (! empty($user->educations()->count()) && (str_contains($reqText, 'degree') || str_contains($reqText, 'education') || str_contains($reqText, 'bachelor') || str_contains($reqText, 'master'))) {
            $eduExpScore += 5;
            $explanation[] = 'Your education may satisfy stated requirements.';
        }
        if (! empty($user->experiences()->count()) && (str_contains($reqText, 'experience') || str_contains($reqText, 'years'))) {
            $eduExpScore += 5;
            $explanation[] = 'Your experience may satisfy stated requirements.';
        }

        $score = $skillScore + $titleScore + $locationScore + $remoteScore + $employmentScore + $sponsorshipScore + $eduExpScore;
        $score = max(0, min(100, $score));

        // Warnings
        $warnings = [];
        if (empty($userSkills)) {
            $warnings[] = 'Add skills to your profile to improve matching.';
        }
        if (! empty($missingOriginal)) {
            $warnings[] = 'Missing required skills: ' . implode(', ', $missingOriginal) . '.';
        }
        if ($job->sponsorship_status === 'unavailable' && $crossBorder) {
            $warnings[] = 'Sponsorship not available for this role.';
        }
        if ($job->sponsorship_status === 'unknown' && $crossBorder) {
            $warnings[] = 'Sponsorship status is unknown — verify with the employer.';
        }
        if (empty($user->resumes()->count())) {
            $warnings[] = 'Upload a resume before applying.';
        }
        if ($latestAnalysis === null) {
            $warnings[] = 'Run resume analysis to improve skill matching.';
        }

        $sponsorshipStatus = $job->sponsorship_status === 'supported'
            ? 'confirmed'
            : ($job->sponsorship_status === 'unavailable' ? 'unavailable' : 'unknown');

        $eligibility = ($score >= 70 && empty($missingOriginal)) ? 'Eligible' : ($score >= 40 ? 'Partial match' : 'Low match');

        // Structured eligibility assessment from available evidence only.
        // Distinguishes confirmed facts vs inferred matches; never fabricates claims.
        $eligibilityAssessment = $this->buildEligibilityAssessment(
            $job,
            $user,
            $profile,
            $latestAnalysis,
            $requiredOriginal,
            $preferredOriginal,
            $matchedSkills,
            $missingOriginal,
            $preferredMatched,
            $crossBorder,
            $userCountry,
            $jobCountry
        );

        // Deterministic, evidence-based summary for explainable recommendations.
        // Separates match quality signals from eligibility concerns and avoids
        // automatic rejection based solely on missing/unknown information.
        $eligibilitySummary = $this->buildEligibilitySummary($eligibilityAssessment, $requiredOriginal, $missingOriginal, $crossBorder, $job);
        $matchQualityReasons = $this->buildMatchQualityReasons($explanation, $matchedSkills, $preferredMatched, $score);
        $eligibilityConcerns = $this->buildEligibilityConcerns($warnings, $eligibilityAssessment, $missingOriginal);

        return [
            'score' => $score,
            'matched_skills' => array_values($matchedSkills),
            'missing_skills' => array_values($missingOriginal),
            'preferred_matched' => array_values($preferredMatched),
            'explanation' => $explanation,
            'warnings' => $warnings,
            'sponsorship_status' => $sponsorshipStatus,
            'eligibility' => $eligibility,
            'eligibility_assessment' => $eligibilityAssessment,
            // Additive explainability fields (backward-compatible): separate match
            // quality from eligibility concerns and provide a conservative summary.
            'eligibility_summary' => $eligibilitySummary,
            'match_quality_reasons' => $matchQualityReasons,
            'eligibility_concerns' => $eligibilityConcerns,
        ];
    }

    /**
     * Transparent, deterministic profile-based assessment with a score
     * breakdown and recommendation. Does not call an AI provider.
     *
     * @param array<string, mixed> $analysis Optional structured job analysis
     * @return array<string, mixed>
     */
    public function scoreWithBreakdown(JobListing $job, User $user, ?Profile $profile = null, array $analysis = []): array
    {
        $base = $this->score($job, $user, $profile);
        $profile ??= $user->profile;
        $prefs = $user->jobSearchPreference;
        $authorization = is_array($profile?->work_authorization) ? $profile->work_authorization : [];
        $preferredLocations = is_array($profile?->preferred_locations) ? $profile->preferred_locations : [];

        $locationDelta = 0;
        $locationNotes = [];
        $remoteTypes = is_array($prefs?->remote_types) ? $prefs->remote_types : [];
        if ($job->remote_type === 'remote' && in_array('remote', $remoteTypes, true)) {
            $locationDelta += 5;
            $locationNotes[] = 'Remote work matches preference.';
        } elseif (! empty($preferredLocations)) {
            $haystack = mb_strtolower((string) $job->location . ' ' . (string) $job->country);
            $matched = false;
            foreach ($preferredLocations as $place) {
                if ($haystack !== '' && str_contains($haystack, mb_strtolower((string) $place))) {
                    $matched = true;
                    break;
                }
            }
            $locationDelta += $matched ? 5 : -10;
            $locationNotes[] = $matched ? 'Location matches preference.' : 'Location is outside preferred locations.';
        }

        $visaDelta = 0;
        $visaNotes = [];
        $needsSponsorship = (bool) ($authorization['needs_sponsorship'] ?? false);
        if ($needsSponsorship && $job->sponsorship_status === 'unavailable') {
            $visaDelta -= 15;
            $visaNotes[] = 'Role does not offer visa sponsorship.';
        }

        $salaryDelta = 0;
        if ($prefs !== null && $prefs->min_salary !== null && $job->salary_max !== null && $job->salary_max < $prefs->min_salary) {
            $salaryDelta -= 10;
        }

        $score = max(0, min(100, (int) $base['score'] + $locationDelta + $visaDelta + $salaryDelta));
        $recommendation = $score >= 75 ? 'Strong Match' : ($score >= 45 ? 'Partial Match' : 'Ineligible / Low Match');

        $gaps = [];
        if ($locationDelta < 0) {
            $gaps[] = 'Location outside preferred locations';
        }
        if ($visaDelta < 0) {
            $gaps[] = 'Visa sponsorship unavailable';
        }
        if ($salaryDelta < 0) {
            $gaps[] = 'Compensation below minimum preference';
        }
        $missing = array_values(array_unique(array_merge((array) ($base['missing_skills'] ?? []), $gaps)));

        return [
            'score' => $score,
            'recommendation' => $recommendation,
            'breakdown' => [
                'skills' => (int) $base['score'],
                'location' => $locationDelta,
                'visa' => $visaDelta,
                'salary' => $salaryDelta,
                'notes' => array_merge($locationNotes, $visaNotes),
            ],
            'matched' => (array) ($base['matched_skills'] ?? []),
            'missing' => $missing,
            'eligibility' => $base['eligibility'] ?? 'unknown',
            'warnings' => (array) ($base['warnings'] ?? []),
        ];
    }

    private const SKILL_SYNONYMS = [
        'js' => 'javascript',
        'javascript' => 'javascript',
        'ts' => 'typescript',
        'typescript' => 'typescript',
        'nodejs' => 'node.js',
        'node.js' => 'node.js',
        'node' => 'node.js',
        'vuejs' => 'vue.js',
        'vue.js' => 'vue.js',
        'vue' => 'vue.js',
        'reactjs' => 'react',
        'react.js' => 'react',
        'react' => 'react',
        'php laravel' => 'laravel',
        'laravel' => 'laravel',
    ];

    private function normalizeSkill(string $skill): string
    {
        $key = strtolower(trim($skill));

        return self::SKILL_SYNONYMS[$key] ?? $key;
    }
    private function tokens(string $text): array
    {
        $text = strtolower($text);
        $parts = preg_split('/[^a-z0-9+#.]+/', $text) ?: [];
        $stop = ['the', 'and', 'for', 'with', 'a', 'an', 'to', 'of', 'in', 'on', 'at', 'is', 'are', 'as', 'by'];
        $out = [];
        foreach ($parts as $p) {
            $p = trim($p);
            if ($p === '' || in_array($p, $stop, true) || strlen($p) < 3) {
                continue;
            }
            $out[] = $p;
        }

        return array_values(array_unique($out));
    }

    /**
     * Build a conservative 4-state eligibility summary from evidence.
     * States: confirmed_eligible, potentially_eligible, needs_verification, likely_ineligible.
     * Never claims sponsorship or eligibility without evidence; missing info => verification, not auto-rejection.
     *
     * @param array<int, array<string,mixed>> $assessment
     * @return array{status:string,label:string,reason:string}
     */
    private function buildEligibilitySummary(array $assessment, array $requiredOriginal, array $missingOriginal, bool $crossBorder, JobListing $job): array
    {
        $byCategory = [];
        foreach ($assessment as $item) {
            if (! empty($item['category'])) {
                $byCategory[(string) $item['category']] = $item;
            }
        }

        $req = $byCategory['required_skills']['status'] ?? 'unknown';
        $auth = $byCategory['work_authorization_location']['status'] ?? 'unknown';
        $spon = $byCategory['sponsorship']['status'] ?? 'unknown';

        $hasBlocker = in_array($auth, ['potential_blocker'], true) || in_array($spon, ['potential_blocker'], true);
        $hasUnknownCritical = in_array($req, ['unknown'], true)
            || in_array($auth, ['unknown'], true)
            || ($crossBorder && in_array($spon, ['unknown'], true));

        // "Likely ineligible" only when supported by explicit evidence (blockers)
        // or clearly missing required skills identified from job evidence.
        if ($hasBlocker) {
            return [
                'status' => 'likely_ineligible',
                'label' => 'Likely ineligible',
                'reason' => 'Explicit evidence indicates a potential eligibility blocker (for example work authorization/location or sponsorship). Verify details before applying.',
            ];
        }
        if ($req === 'missing' && ! empty($missingOriginal)) {
            return [
                'status' => 'likely_ineligible',
                'label' => 'Likely ineligible',
                'reason' => 'Some required skills listed for this role are not evidenced in your profile or latest resume analysis.',
            ];
        }

        if ($req === 'met' && ! $hasUnknownCritical) {
            // Confirmed eligible when key evidenced requirements are met and no blockers/critical unknowns.
            $allKnownOk = true;
            foreach (['work_authorization_location', 'sponsorship', 'education', 'experience', 'language', 'preferred_skills'] as $cat) {
                $st = $byCategory[$cat]['status'] ?? 'unknown';
                if (in_array($st, ['potential_blocker', 'missing'], true)) {
                    $allKnownOk = false;
                    break;
                }
            }
            if ($allKnownOk) {
                return [
                    'status' => 'confirmed_eligible',
                    'label' => 'Confirmed eligible',
                    'reason' => 'Available evidence supports key requirements with no explicit blockers identified. Confirm any job-specific conditions with the employer.',
                ];
            }
        }

        if ($hasUnknownCritical || $req === 'unknown') {
            return [
                'status' => 'needs_verification',
                'label' => 'Needs verification',
                'reason' => 'Some requirements or eligibility factors are unknown or not fully evidenced. Verify them against the job listing and your situation.',
            ];
        }

        return [
            'status' => 'potentially_eligible',
            'label' => 'Potentially eligible',
            'reason' => 'You appear to meet some requirements based on available evidence, but gaps or uncertainties remain. Review details before applying.',
        ];
    }

    /**
     * Match-quality reasons (separate from eligibility concerns).
     *
     * @param list<string> $explanation
     * @param list<string> $matchedSkills
     * @param list<string> $preferredMatched
     * @return list<string>
     */
    private function buildMatchQualityReasons(array $explanation, array $matchedSkills, array $preferredMatched, int $score): array
    {
        $reasons = [];
        foreach ($explanation as $line) {
            // Keep skill/fit reasons; exclude requirement-gap phrasing from match-quality section.
            if (str_contains(strtolower((string) $line), 'missing required skills')) {
                continue;
            }
            $reasons[] = $line;
        }
        if (empty($reasons) && $score > 0) {
            $reasons[] = 'Match score is based on available profile, resume, and job information.';
        }

        return array_values(array_unique($reasons));
    }

    /**
     * Eligibility concerns and requirement gaps (separate from match quality).
     *
     * @param list<string> $warnings
     * @param array<int, array<string,mixed>> $assessment
     * @param list<string> $missingOriginal
     * @return list<string>
     */
    private function buildEligibilityConcerns(array $warnings, array $assessment, array $missingOriginal): array
    {
        $concerns = [];
        foreach ($warnings as $w) {
            $concerns[] = $w;
        }
        foreach ($assessment as $item) {
            $st = $item['status'] ?? '';
            $label = $item['label'] ?? ($item['category'] ?? 'Requirement');
            if ($st === 'potential_blocker') {
                $concerns[] = $label . ': potential blocker based on explicit evidence (verify).';
            }
        }
        if (! empty($missingOriginal)) {
            $concerns[] = 'Missing required skills (gap): ' . implode(', ', $missingOriginal) . '.';
        }

        return array_values(array_unique($concerns));
    }

    /**
     * Build structured, evidence-based eligibility assessment.
     * Statuses: met, missing, unknown, potential_blocker (only when explicitly supported).
     *
     * @return array<int, array<string,mixed>>
     */
    private function buildEligibilityAssessment(
        JobListing $job,
        User $user,
        ?Profile $profile,
        ?ResumeAnalysis $latestAnalysis,
        array $requiredOriginal,
        array $preferredOriginal,
        array $matchedSkills,
        array $missingOriginal,
        array $preferredMatched,
        bool $crossBorder,
        string $userCountry,
        string $jobCountry
    ): array {
        $jobText = strtolower(implode("\n", array_filter([
            (string) $job->title,
            (string) $job->description,
            (string) $job->requirements,
        ])));
        $hasRequirementsText = trim((string) $job->requirements) !== '' || trim((string) $job->description) !== '';

        $assessments = [];
        $assessments[] = $this->assessRequiredSkills($requiredOriginal, $matchedSkills, $missingOriginal);
        $assessments[] = $this->assessPreferredSkills($preferredOriginal, $preferredMatched);
        $assessments[] = $this->assessEducation($jobText, $hasRequirementsText, $user, $latestAnalysis);
        $assessments[] = $this->assessExperience($jobText, $hasRequirementsText, $user, $latestAnalysis);
        $assessments[] = $this->assessLanguage($jobText, $hasRequirementsText, $profile, $latestAnalysis);
        $assessments[] = $this->assessWorkAuthorizationLocation($job, $jobText, $profile, $crossBorder, $userCountry, $jobCountry);
        $assessments[] = $this->assessSponsorship($job, $crossBorder);

        return $assessments;
    }

    /** @return array<string,mixed> */
    private function assessRequiredSkills(array $requiredOriginal, array $matchedSkills, array $missingOriginal): array
    {
        $evidence = [];
        $notes = [];
        if (empty($requiredOriginal)) {
            return [
                'category' => 'required_skills',
                'label' => 'Required skills',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit required skills evidence found in the job listing.'],
                'notes' => ['Requirements may exist but are not specified in structured/listed form.'],
            ];
        }

        if (! empty($matchedSkills)) {
            $evidence[] = 'Matched (confirmed from your profile/resume skills): ' . implode(', ', $matchedSkills) . '.';
        }
        if (! empty($missingOriginal)) {
            $evidence[] = 'Not found in your profile/resume skills: ' . implode(', ', $missingOriginal) . '.';
            $notes[] = 'These skills are listed/derived as required but not currently evidenced in your profile or latest resume analysis.';
            $status = 'missing';
        } else {
            $status = 'met';
            $notes[] = 'All identified required skills are evidenced in your profile or latest resume analysis.';
        }

        return [
            'category' => 'required_skills',
            'label' => 'Required skills',
            'status' => $status,
            'source' => 'confirmed',
            'evidence' => $evidence,
            'notes' => $notes,
        ];
    }

    /** @return array<string,mixed> */
    private function assessPreferredSkills(array $preferredOriginal, array $preferredMatched): array
    {
        if (empty($preferredOriginal)) {
            return [
                'category' => 'preferred_skills',
                'label' => 'Preferred skills',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit preferred skills evidence found in the job listing.'],
                'notes' => ['Preferred skills are not specified; absence is not a blocker.'],
            ];
        }

        $matchedNames = [];
        // $preferredMatched contains normalized tokens; present evidence at category level.
        $evidence = ['Preferred skills indicated by the listing: ' . implode(', ', $preferredOriginal) . '.'];
        if (! empty($preferredMatched)) {
            $evidence[] = 'Some preferred skills appear matched in your profile/resume (confirmed where present).';
            $status = 'met';
            $notes = ['Preferred skills are advantageous but not mandatory.'];
        } else {
            $evidence[] = 'No matching preferred skills evidenced in your profile or latest resume analysis.';
            $status = 'missing';
            $notes = ['Missing preferred skills are not treated as a confirmed blocker.'];
        }

        return [
            'category' => 'preferred_skills',
            'label' => 'Preferred skills',
            'status' => $status,
            'source' => 'confirmed',
            'evidence' => $evidence,
            'notes' => $notes,
        ];
    }

    /** @return array<string,mixed> */
    private function assessEducation(string $jobText, bool $hasRequirementsText, User $user, ?ResumeAnalysis $latestAnalysis): array
    {
        $explicit = preg_match('/\b(bachelor|master|phd|doctorate|degree|diploma|b\.sc|m\.sc|mba|bsc|msc)\b/i', $jobText) === 1
            || preg_match('/\beducation\b/i', $jobText) === 1;

        if (! $explicit) {
            return [
                'category' => 'education',
                'label' => 'Education requirements',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit education requirement detected in the job description/requirements.'],
                'notes' => ['Insufficient evidence to confirm an education requirement.'],
            ];
        }

        $userHasEducation = $user->educations()->exists();
        $analysisEducation = is_array($latestAnalysis?->extracted['education'] ?? null) && count($latestAnalysis->extracted['education']) > 0;
        $evidence = ['The listing mentions education/degree-related requirements (explicit job text).'];

        if ($userHasEducation) {
            $evidence[] = 'Education records are present in your profile (confirmed fact).';
            return [
                'category' => 'education',
                'label' => 'Education requirements',
                'status' => 'met',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Your recorded education may satisfy the stated requirement; verify specific degree/field against the listing.'],
            ];
        }

        if ($analysisEducation) {
            $evidence[] = 'Education appears in your latest resume analysis (inferred from resume).';
            return [
                'category' => 'education',
                'label' => 'Education requirements',
                'status' => 'met',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Education evidence is inferred from resume analysis; confirm details match the requirement.'],
            ];
        }

        return [
            'category' => 'education',
            'label' => 'Education requirements',
            'status' => 'unknown',
            'source' => 'unknown',
            'evidence' => array_merge($evidence, ['No education records found in your profile or latest resume analysis.']),
            'notes' => ['Insufficient candidate evidence to confirm or deny the stated education requirement.'],
        ];
    }

    /** @return array<string,mixed> */
    private function assessExperience(string $jobText, bool $hasRequirementsText, User $user, ?ResumeAnalysis $latestAnalysis): array
    {
        $explicitYears = preg_match('/(\d+)\+?\s*(?:\-\s*\d+\s*)?(?:years?|yrs?)\b/i', $jobText, $m) === 1;
        $explicitMention = $explicitYears || preg_match('/\bexperience\b/i', $jobText) === 1;

        if (! $explicitMention) {
            return [
                'category' => 'experience',
                'label' => 'Experience requirements',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit experience requirement detected in the job description/requirements.'],
                'notes' => ['Insufficient evidence to confirm an experience requirement.'],
            ];
        }

        $requiredYears = $explicitYears ? (int) ($m[1] ?? 0) : null;
        $userHasExperience = $user->experiences()->exists();
        $analysisExperience = is_array($latestAnalysis?->extracted['experience'] ?? null) && count($latestAnalysis->extracted['experience']) > 0;
        $evidence = [];
        if ($requiredYears !== null) {
            $evidence[] = "Listing indicates approximately {$requiredYears}+ year(s) of experience (explicit job text).";
        } else {
            $evidence[] = 'Listing mentions experience requirements (explicit job text).';
        }

        $userYears = $this->estimateExperienceYears($user);

        if ($requiredYears !== null && $userYears !== null) {
            $evidence[] = "Approximately {$userYears} year(s) estimated from your recorded experience (confirmed from profile dates where available).";
            if ($userYears >= $requiredYears) {
                return [
                    'category' => 'experience',
                    'label' => 'Experience requirements',
                    'status' => 'met',
                    'source' => 'inferred',
                    'evidence' => $evidence,
                    'notes' => ['Experience duration is estimated from recorded dates; verify relevance against the role.'],
                ];
            }
            return [
                'category' => 'experience',
                'label' => 'Experience requirements',
                'status' => 'missing',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Recorded experience appears below the stated minimum; relevance/overlap may vary.'],
            ];
        }

        if ($userHasExperience) {
            $evidence[] = 'Experience records are present in your profile (confirmed fact).';
            return [
                'category' => 'experience',
                'label' => 'Experience requirements',
                'status' => $requiredYears !== null ? 'unknown' : 'met',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => [$requiredYears !== null
                    ? 'Insufficient date evidence to confirm the stated years requirement; verify your total relevant experience.'
                    : 'Your recorded experience may satisfy the stated requirement; verify relevance.'],
            ];
        }

        if ($analysisExperience) {
            $evidence[] = 'Experience appears in your latest resume analysis (inferred from resume).';
            return [
                'category' => 'experience',
                'label' => 'Experience requirements',
                'status' => 'unknown',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Experience evidence is inferred from resume analysis; confirm duration/relevance.'],
            ];
        }

        return [
            'category' => 'experience',
            'label' => 'Experience requirements',
            'status' => 'unknown',
            'source' => 'unknown',
            'evidence' => array_merge($evidence, ['No experience records found in your profile or latest resume analysis.']),
            'notes' => ['Insufficient candidate evidence to confirm or deny the stated experience requirement.'],
        ];
    }

    /** @return array<string,mixed> */
    private function assessLanguage(string $jobText, bool $hasRequirementsText, ?Profile $profile, ?ResumeAnalysis $latestAnalysis): array
    {
        $languages = ['english', 'german', 'french', 'spanish', 'italian', 'dutch', 'portuguese', 'chinese', 'japanese', 'korean', 'arabic', 'hindi'];
        $mentioned = [];
        foreach ($languages as $lang) {
            if (preg_match('/\b' . preg_quote($lang, '/') . '\b/i', $jobText)) {
                $mentioned[] = ucfirst($lang);
            }
        }
        $explicitReq = preg_match('/\b(fluent|proficien(?:t|cy)|native|language(?:s)?\s+required|language\s+skills)\b/i', $jobText) === 1 || ! empty($mentioned);

        if (! $explicitReq) {
            return [
                'category' => 'language',
                'label' => 'Language requirements',
                'status' => 'unknown',
                'source' => 'unknown',
                'evidence' => ['No explicit language requirement detected in the job description/requirements.'],
                'notes' => ['Insufficient evidence to confirm language requirements.'],
            ];
        }

        $evidence = ['Language-related requirement mentioned in the listing (explicit job text).'];
        if (! empty($mentioned)) {
            $evidence[] = 'Languages referenced: ' . implode(', ', array_values(array_unique($mentioned))) . '.';
        }
        // Candidate language proficiency is not a structured profile field; avoid fabrication.
        return [
            'category' => 'language',
            'label' => 'Language requirements',
            'status' => 'unknown',
            'source' => 'unknown',
            'evidence' => $evidence,
            'notes' => ['Insufficient evidence in your profile/resume analysis to confirm language proficiency. Verify this requirement directly.'],
        ];
    }

    /** @return array<string,mixed> */
    private function assessWorkAuthorizationLocation(
        JobListing $job,
        string $jobText,
        ?Profile $profile,
        bool $crossBorder,
        string $userCountry,
        string $jobCountry
    ): array {
        $evidence = [];
        $notes = [];
        $explicitRestriction = preg_match('/\b(must be (located|based)|must have (the )?right to work|work authori[sz]ation required|authorized to work|valid work permit|no remote|on-?site only|must reside)\b/i', $jobText) === 1;

        if ($job->remote_type === 'remote') {
            $evidence[] = 'Role is listed as remote (confirmed job field).';
            if ($explicitRestriction) {
                $evidence[] = 'Listing text includes location/authorization restrictions (explicit job text).';
                return [
                    'category' => 'work_authorization_location',
                    'label' => 'Work authorization / location',
                    'status' => 'unknown',
                    'source' => 'inferred',
                    'evidence' => $evidence,
                    'notes' => ['Remote status and stated restrictions may conflict; verify location/authorization eligibility with the employer.'],
                ];
            }
            return [
                'category' => 'work_authorization_location',
                'label' => 'Work authorization / location',
                'status' => 'met',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Remote work may reduce location constraints; confirm any country/time-zone limits stated by the employer.'],
            ];
        }

        if ($jobCountry !== '' || trim((string) $job->location) !== '') {
            $loc = trim(implode(', ', array_filter([(string) $job->location, (string) $job->country])));
            $evidence[] = "Job location: {$loc} (confirmed job field).";
        } else {
            $evidence[] = 'Job location/country not specified.';
        }

        if ($userCountry !== '') {
            $evidence[] = "Your profile country: {$userCountry} (confirmed profile field).";
        } else {
            $notes[] = 'Your country/location is not set in your profile; location eligibility cannot be fully assessed.';
        }

        if ($explicitRestriction) {
            $evidence[] = 'Listing states explicit location/work-authorization restrictions (explicit job text).';
            $status = ($crossBorder || $userCountry === '') ? 'potential_blocker' : 'unknown';
            $notes[] = $crossBorder
                ? 'Potential blocker based on explicit restriction and differing/unknown location; verify work authorization/relocation requirements.'
                : 'Explicit restrictions stated; verify you meet them.';
            return [
                'category' => 'work_authorization_location',
                'label' => 'Work authorization / location',
                'status' => $status,
                'source' => $crossBorder ? 'inferred' : 'unknown',
                'evidence' => $evidence,
                'notes' => $notes,
            ];
        }

        if ($crossBorder) {
            $evidence[] = 'Job country differs from your profile country (inferred from provided locations).';
            return [
                'category' => 'work_authorization_location',
                'label' => 'Work authorization / location',
                'status' => 'unknown',
                'source' => 'inferred',
                'evidence' => $evidence,
                'notes' => ['Cross-border/on-site eligibility depends on work authorization and employer policy; insufficient explicit evidence to confirm.'],
            ];
        }

        if ($jobCountry !== '' && $userCountry !== '' && $jobCountry === $userCountry) {
            return [
                'category' => 'work_authorization_location',
                'label' => 'Work authorization / location',
                'status' => 'met',
                'source' => 'confirmed',
                'evidence' => $evidence,
                'notes' => ['Job and profile country match (confirmed fields). Specific work authorization rules are not stated.'],
            ];
        }

        return [
            'category' => 'work_authorization_location',
            'label' => 'Work authorization / location',
            'status' => 'unknown',
            'source' => 'unknown',
            'evidence' => $evidence ?: ['Insufficient location/work-authorization evidence in the listing or your profile.'],
            'notes' => $notes ?: ['Unable to confirm location/work-authorization eligibility from available evidence.'],
        ];
    }

    /** @return array<string,mixed> */
    private function assessSponsorship(JobListing $job, bool $crossBorder): array
    {
        $statusField = (string) ($job->sponsorship_status ?? 'unknown');
        $evidence = [];
        if ($job->sponsorship_evidence) {
            $evidence[] = 'Listing evidence: ' . $job->sponsorship_evidence . ' (provided by source).';
        }
        $evidence[] = "Sponsorship status (job field): {$statusField}.";

        if ($statusField === 'supported') {
            return [
                'category' => 'sponsorship',
                'label' => 'Sponsorship availability',
                'status' => 'met',
                'source' => 'confirmed',
                'evidence' => $evidence,
                'notes' => ['Sponsorship is indicated as supported by the listing; confirm specifics with the employer.'],
            ];
        }

        if ($statusField === 'unavailable') {
            $blocker = $crossBorder;
            return [
                'category' => 'sponsorship',
                'label' => 'Sponsorship availability',
                'status' => $blocker ? 'potential_blocker' : 'missing',
                'source' => 'confirmed',
                'evidence' => $evidence,
                'notes' => [$blocker
                    ? 'Sponsorship is explicitly unavailable and the role appears cross-border; this may block eligibility if you require sponsorship.'
                    : 'Sponsorship is explicitly unavailable for this role.'],
            ];
        }

        return [
            'category' => 'sponsorship',
            'label' => 'Sponsorship availability',
            'status' => 'unknown',
            'source' => 'confirmed',
            'evidence' => $evidence,
            'notes' => ['Sponsorship status is unknown; verify directly with the employer (no claim is made).'],
        ];
    }

    /**
     * Estimate total experience years from recorded profile experiences (best-effort).
     * Returns null when insufficient date evidence exists.
     */
    private function estimateExperienceYears(User $user): ?int
    {
        $experiences = $user->experiences()->get();
        if ($experiences->isEmpty()) {
            return null;
        }

        $totalDays = 0;
        $hasDates = false;
        foreach ($experiences as $exp) {
            $start = $exp->start_date;
            $end = $exp->end_date ?? ($exp->is_current ? now() : null);
            if ($start && $end) {
                $hasDates = true;
                $totalDays += max(0, $start->diffInDays($end));
            }
        }

        if (! $hasDates) {
            return null;
        }

        return (int) floor($totalDays / 365);
    }
}
