<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\JobSearchPreference;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class JobPreferenceController extends Controller
{
    public function show(Request $request): JsonResponse
    {
        $pref = JobSearchPreference::where('user_id', $request->user()->id)->first();

        return response()->json(['preferences' => $pref]);
    }

    public function update(Request $request): JsonResponse
    {
        $data = $request->validate([
            'countries' => ['nullable', 'array'],
            'countries.*' => ['string', 'max:80'],
            'titles' => ['nullable', 'array'],
            'titles.*' => ['string', 'max:120'],
            'keywords' => ['nullable', 'array'],
            'keywords.*' => ['string', 'max:80'],
            'remote_types' => ['nullable', 'array'],
            'remote_types.*' => ['string', 'in:remote,hybrid,on_site'],
            'employment_types' => ['nullable', 'array'],
            'employment_types.*' => ['string', 'max:80'],
            'min_salary' => ['nullable', 'integer', 'min:0'],
            'salary_currency' => ['nullable', 'string', 'max:10'],
            'experience_level' => ['nullable', 'string', 'max:40'],
            'industries' => ['nullable', 'array'],
            'industries.*' => ['string', 'max:80'],
            'sponsorship_preference' => ['nullable', 'string', 'in:supported,any'],
            'min_match_score' => ['nullable', 'integer', 'min:0', 'max:100'],
        ]);

        $pref = JobSearchPreference::updateOrCreate(
            ['user_id' => $request->user()->id],
            $data
        );

        return response()->json(['preferences' => $pref]);
    }

    public function destroy(Request $request): JsonResponse
    {
        JobSearchPreference::where('user_id', $request->user()->id)->delete();

        return response()->json(['message' => 'Preferences cleared.']);
    }
}
