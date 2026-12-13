<?php

namespace App\Services;

use App\Models\User;

/** Computes profile completeness from authoritative user-owned data only. */
class CareerProfileService
{
    /** @return array<string, mixed> */
    public function completeness(User $user): array
    {
        $profile = $user->profile;
        $education = $user->educations()->count();
        $experience = $user->experiences()->count();
        $skills = is_array($profile?->skills) ? count($profile->skills) : 0;
        $certifications = $user->certifications()->count();
        $projects = $user->projects()->count();
        $preferences = $user->jobSearchPreference;
        $resumes = $user->resumes()->count();

        $checks = [
            'personal' => ! empty($user->name) && ! empty($user->email),
            'headline' => ! empty($profile?->headline),
            'summary' => ! empty($profile?->summary),
            'location' => ! empty($profile?->location) || ! empty($profile?->country),
            'education' => $education > 0,
            'experience' => $experience > 0,
            'skills' => $skills > 0,
            'certifications' => $certifications > 0,
            'projects' => $projects > 0,
            'preferences' => $preferences !== null,
            'resume' => $resumes > 0,
        ];

        $passed = count(array_filter($checks));
        $total = count($checks);

        return [
            'percent' => (int) round($passed / $total * 100),
            'checks' => $checks,
            'missing' => array_keys(array_filter($checks, fn ($ok) => ! $ok)),
            'counts' => [
                'education' => $education,
                'experience' => $experience,
                'skills' => $skills,
                'certifications' => $certifications,
                'projects' => $projects,
                'resumes' => $resumes,
            ],
        ];
    }
}
