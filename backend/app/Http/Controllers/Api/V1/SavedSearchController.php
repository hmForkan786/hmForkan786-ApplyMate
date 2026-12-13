<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\SavedSearch;
use App\Services\JobSearchCriteriaService;
use App\Services\SavedSearchAlertService;
use Illuminate\Database\QueryException;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Log;
use Illuminate\Validation\Rule;
use Illuminate\Validation\ValidationException;
use Throwable;

/**
 * Authenticated, user-owned Saved Search CRUD.
 *
 * Criteria is validated structured JSON (filters/sort only) and never stores
 * credentials or sensitive API configuration.
 */
class SavedSearchController extends Controller
{
    public function __construct(
        private JobSearchCriteriaService $criteriaService,
        private SavedSearchAlertService $alertService,
    ) {}

    public function index(Request $request): JsonResponse
    {
        $searches = SavedSearch::where('user_id', $request->user()->id)
            ->latest()
            ->get();

        return response()->json(['saved_searches' => $searches]);
    }

    public function store(Request $request): JsonResponse
    {
        $data = $this->validatePayload($request);

        // Avoid duplicate records for the same user+name.
        $existing = SavedSearch::where('user_id', $request->user()->id)
            ->where('name', $data['name'])
            ->first();

        if ($existing) {
            // If criteria provided, treat as update to avoid duplicate records.
            $existing->fill($data);
            $this->initializeAlertWatermark($existing, $data['alerts_enabled'] ?? $existing->alerts_enabled);
            $existing->save();

            return response()->json(['saved_search' => $existing->fresh(), 'updated' => true], 200);
        }

        $search = new SavedSearch($data);
        $search->user_id = $request->user()->id;
        $this->initializeAlertWatermark($search, $data['alerts_enabled'] ?? false);
        $search->save();

        return response()->json(['saved_search' => $search->fresh()], 201);
    }

    /**
     * User-initiated alert check. This is deliberately a thin HTTP wrapper over
     * the existing service: the returned integer is the actual number of
     * notifications created during this run, not a count of matching jobs.
     */
    public function check(Request $request, SavedSearch $savedSearch): JsonResponse
    {
        $this->authorizeOwnership($request, $savedSearch);

        if (! $savedSearch->alerts_enabled) {
            return response()->json([
                'message' => 'Enable alerts before checking this saved search.',
            ], 422);
        }

        try {
            $alertsCreated = $this->alertService->processSearch($savedSearch);
        } catch (QueryException $e) {
            Log::warning('Saved-search manual alert check unavailable', [
                'saved_search_id' => $savedSearch->id,
                'error' => $e->getMessage(),
            ]);

            return response()->json([
                'message' => 'The saved-search alert check is temporarily unavailable.',
            ], 503);
        } catch (Throwable $e) {
            Log::error('Saved-search manual alert check failed', [
                'saved_search_id' => $savedSearch->id,
                'error' => $e->getMessage(),
            ]);

            return response()->json([
                'message' => 'The saved-search alert check could not be completed.',
            ], 500);
        }

        $message = match (true) {
            $alertsCreated === 0 => 'No new alerts created.',
            $alertsCreated === 1 => '1 new in-app alert created.',
            default => "{$alertsCreated} new in-app alerts created.",
        };

        return response()->json([
            'message' => $message,
            'alerts_created' => $alertsCreated,
            'saved_search' => [
                'id' => $savedSearch->id,
                'name' => $savedSearch->name,
                'alerts_enabled' => $savedSearch->alerts_enabled,
                'last_alerted_at' => $savedSearch->fresh()?->last_alerted_at,
            ],
        ], 201);
    }

    public function show(Request $request, SavedSearch $savedSearch): JsonResponse
    {
        $this->authorizeOwnership($request, $savedSearch);

        return response()->json(['saved_search' => $savedSearch]);
    }

    public function update(Request $request, SavedSearch $savedSearch): JsonResponse
    {
        $this->authorizeOwnership($request, $savedSearch);

        $data = $this->validatePayload($request, $savedSearch, true);

        if (isset($data['name']) && $data['name'] !== $savedSearch->name) {
            $duplicate = SavedSearch::where('user_id', $request->user()->id)
                ->where('name', $data['name'])
                ->where('id', '!=', $savedSearch->id)
                ->exists();
            if ($duplicate) {
                throw ValidationException::withMessages([
                    'name' => ['You already have a saved search with this name.'],
                ]);
            }
        }

        $wasEnabled = $savedSearch->alerts_enabled;
        $savedSearch->fill($data);
        if (array_key_exists('alerts_enabled', $data) && $data['alerts_enabled'] && ! $wasEnabled) {
            // Enabling alerts should not backfill historical jobs.
            $savedSearch->last_alerted_at = now();
        }
        $savedSearch->save();

        return response()->json(['saved_search' => $savedSearch->fresh()]);
    }

    public function destroy(Request $request, SavedSearch $savedSearch): JsonResponse
    {
        $this->authorizeOwnership($request, $savedSearch);
        $savedSearch->delete();

        return response()->json(['message' => 'Saved search deleted.']);
    }

    /**
     * @return array<string,mixed>
     */
    private function validatePayload(Request $request, ?SavedSearch $current = null, bool $sometimes = false): array
    {
        $rules = [
            'name' => [$sometimes ? 'sometimes' : 'required', 'string', 'max:120'],
            'criteria' => [$sometimes ? 'sometimes' : 'nullable', 'array'],
            'alerts_enabled' => [$sometimes ? 'sometimes' : 'nullable', 'boolean'],
            'alert_frequency_minutes' => [$sometimes ? 'sometimes' : 'nullable', 'integer', Rule::in([15, 60, 360, 720, 1440])],
        ];

        foreach ($this->criteriaService->criteriaRules(true) as $key => $rule) {
            $rules['criteria.'.$key] = $rule;
        }

        $data = $request->validate($rules);

        $criteria = $data['criteria'] ?? ($current?->criteria ?? []);
        $criteria = $this->criteriaService->normalizeCriteria(is_array($criteria) ? $criteria : []);

        // Score-dependent criteria requires matching semantics to remain deterministic
        // (reused from discovery); no AI calls are made for alert matching.
        if (array_key_exists('criteria', $data) || $current === null) {
            $data['criteria'] = $criteria ?: null;
        } elseif (array_key_exists('criteria', $data) && empty($criteria)) {
            $data['criteria'] = null;
        }

        if (! array_key_exists('alert_frequency_minutes', $data) && $current === null) {
            $data['alert_frequency_minutes'] = 1440;
        }

        return $data;
    }

    private function initializeAlertWatermark(SavedSearch $search, bool $enabled): void
    {
        if ($enabled && ! $search->last_alerted_at) {
            // Start from "now" so enabling alerts does not notify on historical jobs.
            $search->last_alerted_at = now();
        }
    }

    private function authorizeOwnership(Request $request, SavedSearch $savedSearch): void
    {
        if ($savedSearch->user_id !== $request->user()->id) {
            abort(403, 'Forbidden.');
        }
    }
}
