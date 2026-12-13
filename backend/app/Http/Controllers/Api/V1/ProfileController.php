<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Profile;
use App\Models\User;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Validation\Rule;

class ProfileController extends Controller
{
    public function show(Request $request): JsonResponse
    {
        $user = $request->user()->load(['profile', 'educations', 'experiences', 'resumes',
            'certifications', 'projects', 'languages']);

        return response()->json([
            'user' => $user->only(['id', 'name', 'email', 'created_at', 'updated_at']),
            'profile' => $user->profile,
            'educations' => $user->educations,
            'experiences' => $user->experiences,
            'certifications' => $user->certifications,
            'projects' => $user->projects,
            'languages' => $user->languages,
            'skills' => $user->profile?->skills ?? [],
            'resumes' => $user->resumes,
            'completeness' => app(\App\Services\CareerProfileService::class)->completeness($user),
        ]);
    }

    public function update(Request $request): JsonResponse
    {
        $user = $request->user();

        $data = $request->validate([
            'name' => ['sometimes', 'required', 'string', 'max:255'],
            'email' => ['sometimes', 'required', 'string', 'lowercase', 'email', 'max:255', Rule::unique('users', 'email')->ignore($user->id)],
            'phone' => ['nullable', 'string', 'max:40'],
            'location' => ['nullable', 'string', 'max:255'],
            'country' => ['nullable', 'string', 'max:80'],
            'summary' => ['nullable', 'string', 'max:5000'],
            'headline' => ['nullable', 'string', 'max:255'],
            'preferred_locations' => ['nullable', 'array'],
            'preferred_locations.*' => ['string', 'max:120'],
            'linkedin_url' => ['nullable', 'url', 'max:500'],
            'portfolio_url' => ['nullable', 'url', 'max:500'],
            'website_url' => ['nullable', 'url', 'max:500'],
            'work_authorization' => ['nullable', 'array'],
            'relocation_willing' => ['nullable', 'boolean'],
            'dealbreakers' => ['nullable', 'array'],
            'skills' => ['nullable', 'array'],
            'skills.*' => ['string', 'max:60'],
        ]);

        if (isset($data['name'])) {
            $user->name = $data['name'];
        }
        if (isset($data['email'])) {
            $user->email = $data['email'];
        }
        $user->save();

        $profile = Profile::firstOrNew(['user_id' => $user->id]);
        $profile->fill([
            'phone' => array_key_exists('phone', $data) ? $data['phone'] : $profile->phone,
            'location' => array_key_exists('location', $data) ? $data['location'] : $profile->location,
            'country' => array_key_exists('country', $data) ? $data['country'] : $profile->country,
            'summary' => array_key_exists('summary', $data) ? $data['summary'] : $profile->summary,
            'headline' => array_key_exists('headline', $data) ? $data['headline'] : $profile->headline,
            'preferred_locations' => array_key_exists('preferred_locations', $data) ? $data['preferred_locations'] : $profile->preferred_locations,
            'linkedin_url' => array_key_exists('linkedin_url', $data) ? $data['linkedin_url'] : $profile->linkedin_url,
            'portfolio_url' => array_key_exists('portfolio_url', $data) ? $data['portfolio_url'] : $profile->portfolio_url,
            'website_url' => array_key_exists('website_url', $data) ? $data['website_url'] : $profile->website_url,
            'work_authorization' => array_key_exists('work_authorization', $data) ? $data['work_authorization'] : $profile->work_authorization,
            'relocation_willing' => array_key_exists('relocation_willing', $data)
                ? $data['relocation_willing']
                : ($profile->relocation_willing ?? false),
            'dealbreakers' => array_key_exists('dealbreakers', $data) ? $data['dealbreakers'] : $profile->dealbreakers,
        ]);
        if (array_key_exists('skills', $data)) {
            $profile->skills = array_values(array_unique(array_filter($data['skills'] ?? [])));
        }
        $profile->user_id = $user->id;
        $profile->save();

        return response()->json([
            'user' => $user->only(['id', 'name', 'email', 'created_at', 'updated_at']),
            'profile' => $profile->fresh(),
            'skills' => $profile->skills ?? [],
        ]);
    }

    public function skillsIndex(Request $request): JsonResponse
    {
        $profile = $request->user()->profile;

        return response()->json(['skills' => $profile?->skills ?? []]);
    }

    public function addSkill(Request $request): JsonResponse
    {
        $data = $request->validate([
            'skill' => ['required', 'string', 'max:60'],
        ]);

        $user = $request->user();
        $profile = Profile::firstOrCreate(['user_id' => $user->id]);
        $skills = $profile->skills ?? [];
        $skill = trim($data['skill']);
        if (! in_array($skill, $skills, true)) {
            $skills[] = $skill;
            $profile->skills = array_values($skills);
            $profile->save();
        }

        return response()->json(['skills' => $profile->skills ?? []]);
    }

    public function removeSkill(Request $request, string $skill): JsonResponse
    {
        $user = $request->user();
        $profile = Profile::firstOrCreate(['user_id' => $user->id]);
        $decoded = urldecode($skill);
        $skills = array_values(array_filter(
            $profile->skills ?? [],
            fn ($s) => $s !== $decoded
        ));
        $profile->skills = $skills;
        $profile->save();

        return response()->json(['skills' => $profile->skills ?? []]);
    }
}
