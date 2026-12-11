<?php

namespace App\Services;

use App\Models\JobListing;
use App\Models\Profile;
use App\Models\User;

class JobMatchingService
{
    /**
     * Build a global skill vocabulary from all profiles.
     *
     * @return list<string>
     */
    public function skillVocabulary(): array
    {
        return \App\Models\Profile::query()
            ->whereNotNull('skills')
            ->pluck('skills')
            ->flatten()
            ->map(fn ($s) => strtolower(trim((string) $s)))
            ->filter()
            ->unique()
            ->values()
            ->all();
    }

    /**
     * Score a single job for a user.
     *
     * @return array{score:int,matched_skills:list<string>,missing_skills:list<string>,explanation:list<string>,warnings:list<string>,sponsorship:string,eligibility:string}
     */
    public function score(JobListing $job, User $user, ?Profile $profile): array
    {
        $userSkillsOriginal = array_values(array_unique(array_filter($profile?->skills ?? [])));
        $userSkills = array_map('strtolower', array_map('trim', $userSkillsOriginal));
        $userSkills = array_values(array_unique(array_filter($userSkills)));

        $vocabOriginal = \App\Models\Profile::query()
            ->whereNotNull('skills')
            ->pluck('skills')
            ->flatten()
            ->map(fn ($s) => trim((string) $s))
            ->filter()
            ->unique()
            ->values()
            ->all();

        $jobText = strtolower(implode(' ', array_filter([
            $job->title,
            $job->description,
            $job->requirements,
            $job->company_name,
            $job->location,
            $job->country,
        ])));

        // 1. Skills (40 pts)
        // Candidate skills from job text: global vocabulary + comma-separated
        // tokens from requirements (so job-specific skills are captured even
        // when no profile has declared them yet).
        $candidates = $vocabOriginal;
        foreach (preg_split('/[,;\\n]/', (string) ($job->requirements ?? '')) as $token) {
            $token = trim($token, " \t\n\r\0\x0B.");
            if ($token !== '' && strlen($token) <= 40) {
                $candidates[] = $token;
            }
        }
        // Dedup case-insensitively, preserving first casing.
        $seen = [];
        $uniqueCandidates = [];
        foreach ($candidates as $c) {
            $k = strtolower($c);
            if (isset($seen[$k])) {
                continue;
            }
            $seen[$k] = true;
            $uniqueCandidates[] = $c;
        }

        $jobSkillsOriginal = array_values(array_filter($uniqueCandidates, fn ($s) => str_contains($jobText, strtolower($s))));
        if (empty($jobSkillsOriginal)) {
            $matchedOriginal = array_values(array_filter($userSkillsOriginal, fn ($s) => str_contains($jobText, strtolower($s))));
            $missingOriginal = [];
            $skillScore = empty($userSkills) ? 0 : (count($matchedOriginal) > 0 ? 20 : 0);
            $explanation = [];
            if (count($matchedOriginal) > 0) {
                $explanation[] = 'Your skills appear in this job posting.';
            }
        } else {
            $jobSkillsLower = array_map('strtolower', $jobSkillsOriginal);
            $matchedOriginal = array_values(array_filter($userSkillsOriginal, fn ($s) => in_array(strtolower($s), $jobSkillsLower, true)));
            $missingOriginal = array_values(array_filter($jobSkillsOriginal, fn ($s) => ! in_array(strtolower($s), $userSkills, true)));
            $ratio = count($jobSkillsOriginal) > 0 ? count($matchedOriginal) / count($jobSkillsOriginal) : 0;
            $skillScore = (int) round($ratio * 40);
            $explanation = [];
            if (count($matchedOriginal) > 0) {
                $explanation[] = sprintf('Matched %d of %d identified skills.', count($matchedOriginal), count($jobSkillsOriginal));
            }
            if (count($missingOriginal) > 0) {
                $explanation[] = sprintf('Missing skills: %s.', implode(', ', $missingOriginal));
            }
        }

        $matched = array_values($matchedOriginal);
        $missing = array_values($missingOriginal);

        // 2. Title/keyword relevance (20 pts)
        $userTokens = array_unique(array_merge(
            $userSkills,
            $this->tokens($profile?->summary ?? '')
        ));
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

        // 4. Remote availability boost (5 pts)
        $remoteScore = in_array($job->remote_type, ['remote', 'hybrid'], true) ? 5 : 0;

        // 5. Employment type (5 pts) — flat availability
        $employmentScore = $job->employment_type ? 5 : 0;

        // 6. Sponsorship (10 pts)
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
        if (! empty($profile?->experiences?->count()) && (str_contains($reqText, 'experience') || str_contains($reqText, 'years'))) {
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
        if (! empty($missing)) {
            $warnings[] = 'Missing skills: ' . implode(', ', $missing) . '.';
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

        $eligibility = ($score >= 70 && empty($missing)) ? 'Eligible' : ($score >= 40 ? 'Partial match' : 'Low match');

        return [
            'score' => $score,
            'matched_skills' => array_values($matched),
            'missing_skills' => array_values($missing),
            'explanation' => $explanation,
            'warnings' => $warnings,
            'sponsorship_status' => $job->sponsorship_status,
            'eligibility' => $eligibility,
        ];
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
}
