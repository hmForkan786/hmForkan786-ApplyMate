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
        $user = $request->user()->load(['profile', 'educations', 'experiences', 'resumes']);

        return response()->json([
            'user' => $user->only(['id', 'name', 'email', 'created_at', 'updated_at']),
            'profile' => $user->profile,
            'educations' => $user->educations,
            'experiences' => $user->experiences,
            'skills' => $user->profile?->skills ?? [],
            'resumes' => $user->resumes,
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
