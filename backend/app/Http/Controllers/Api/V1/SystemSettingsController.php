<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\SystemSetting;
use App\Services\SystemSettingsService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class SystemSettingsController extends Controller
{
    public function index(Request $request): JsonResponse
    {
        $last = SystemSetting::query()->with('updatedBy')->latest('updated_at')->first();

        return response()->json([
            'settings' => SystemSettingsService::all(),
            'definitions' => collect(SystemSettingsService::DEFINITIONS)
                ->map(fn (array $definition) => ['label' => $definition['label'], 'default' => $definition['default']])
                ->all(),
            'can_edit' => (bool) $request->user()?->isSuperAdmin(),
            'last_changed' => $last ? [
                'at' => $last->updated_at?->toIso8601String(),
                'by' => $last->updatedBy?->email,
            ] : null,
        ]);
    }

    public function update(Request $request): JsonResponse
    {
        $actor = $request->user();
        if (! $actor->isSuperAdmin()) {
            abort(403, 'Only a Super Admin can change system settings.');
        }

        $changes = $request->validate([
            'registration_enabled' => ['sometimes', 'boolean'],
            'recommended_min_score' => ['sometimes', 'integer', 'min:0', 'max:100'],
        ]);

        if ($changes === []) {
            return response()->json(['message' => 'No settings were provided.'], 422);
        }

        return response()->json([
            'message' => 'System settings saved.',
            'settings' => SystemSettingsService::update($changes, $actor),
        ]);
    }
}
