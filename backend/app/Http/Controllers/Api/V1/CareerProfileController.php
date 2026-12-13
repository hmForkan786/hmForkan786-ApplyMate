<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Certification;
use App\Models\Language;
use App\Models\Project;
use App\Services\AiConsentService;
use App\Services\CareerProfileService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class CareerProfileController extends Controller
{
    public function completeness(Request $request): JsonResponse
    {
        return response()->json(app(CareerProfileService::class)->completeness($request->user()));
    }

    public function consent(Request $request): JsonResponse
    {
        $data = $request->validate([
            'enabled' => ['required', 'boolean'],
            'provider' => ['nullable', 'string', 'max:40'],
            'scope' => ['nullable', 'array'],
            'scope.*' => ['string', 'max:40'],
        ]);
        $service = app(AiConsentService::class);
        $profile = $data['enabled']
            ? $service->grant($request->user(), (string) ($data['provider'] ?? 'openrouter'), $data['scope'] ?? ['job_analysis'])
            : $service->revoke($request->user());

        return response()->json(['ai_consent' => $profile->ai_consent]);
    }

    public function certifications(Request $request): JsonResponse
    {
        return response()->json(['data' => $request->user()->certifications()->latest()->get()]);
    }

    public function storeCertification(Request $request): JsonResponse
    {
        $data = $request->validate([
            'name' => ['required', 'string', 'max:255'],
            'issuer' => ['nullable', 'string', 'max:255'],
            'issue_date' => ['nullable', 'date'],
            'expiry_date' => ['nullable', 'date'],
            'credential_id' => ['nullable', 'string', 'max:120'],
            'credential_url' => ['nullable', 'url', 'max:500'],
        ]);
        $record = $request->user()->certifications()->create($data);

        return response()->json(['data' => $record], 201);
    }

    public function deleteCertification(Request $request, int $certification): JsonResponse
    {
        $record = Certification::where('id', $certification)->where('user_id', $request->user()->id)->firstOrFail();
        $record->delete();

        return response()->json(['deleted' => true]);
    }

    public function projects(Request $request): JsonResponse
    {
        return response()->json(['data' => $request->user()->projects()->latest()->get()]);
    }

    public function storeProject(Request $request): JsonResponse
    {
        $data = $request->validate([
            'title' => ['required', 'string', 'max:255'],
            'description' => ['nullable', 'string', 'max:5000'],
            'role' => ['nullable', 'string', 'max:120'],
            'tech_stack' => ['nullable', 'array'],
            'repository_url' => ['nullable', 'url', 'max:500'],
            'live_url' => ['nullable', 'url', 'max:500'],
        ]);
        $record = $request->user()->projects()->create($data);

        return response()->json(['data' => $record], 201);
    }

    public function deleteProject(Request $request, int $project): JsonResponse
    {
        $record = Project::where('id', $project)->where('user_id', $request->user()->id)->firstOrFail();
        $record->delete();

        return response()->json(['deleted' => true]);
    }

    public function languages(Request $request): JsonResponse
    {
        return response()->json(['data' => $request->user()->languages()->get()]);
    }

    public function storeLanguage(Request $request): JsonResponse
    {
        $data = $request->validate([
            'name' => ['required', 'string', 'max:80'],
            'proficiency' => ['required', 'string', 'max:40'],
        ]);
        $record = $request->user()->languages()->create($data);

        return response()->json(['data' => $record], 201);
    }

    public function deleteLanguage(Request $request, int $language): JsonResponse
    {
        $record = Language::where('id', $language)->where('user_id', $request->user()->id)->firstOrFail();
        $record->delete();

        return response()->json(['deleted' => true]);
    }
}
