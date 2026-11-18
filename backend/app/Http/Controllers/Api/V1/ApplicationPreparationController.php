<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\ApplicationPreparation;
use App\Services\ApplicationPreparationService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ApplicationPreparationController extends Controller
{
    public function __construct(private ApplicationPreparationService $service) {}

    public function show(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $prep = ApplicationPreparation::where('application_id', $application->id)->first();

        return response()->json(['preparation' => $prep]);
    }

    public function prepare(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $data = $request->validate([
            'type' => ['nullable', 'string', 'max:40'],
        ]);

        try {
            $prep = $this->service->prepare($request->user(), $application, $data['type'] ?? 'full');
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json(['preparation' => $prep], 201);
    }

    public function regenerate(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $data = $request->validate([
            'type' => ['nullable', 'string', 'max:40'],
        ]);

        try {
            $prep = $this->service->prepare($request->user(), $application, $data['type'] ?? 'full');
        } catch (\RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json(['preparation' => $prep]);
    }

    public function update(Request $request, Application $application): JsonResponse
    {
        if ($application->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }

        $prep = ApplicationPreparation::where('application_id', $application->id)->firstOrFail();

        $data = $request->validate([
            'content' => ['nullable', 'array'],
            'notes' => ['nullable', 'string'],
        ]);

        if (array_key_exists('content', $data)) {
            $prep->content = $data['content'];
        }
        if (array_key_exists('notes', $data)) {
            $prep->notes = $data['notes'];
        }
        $prep->save();

        return response()->json(['preparation' => $prep->fresh()]);
    }
}
