<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Services\ApplicationExecutionService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

/**
 * Execution assistant endpoints for guided, manual-only application execution.
 * Enforces ownership and explicit confirmation requirements.
 */
class ApplicationExecutionController extends Controller
{
    public function __construct(private ApplicationExecutionService $execution) {}

    public function show(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application);
        return response()->json($this->execution->get($request->user(), $application));
    }

    public function prepare(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application);
        return response()->json($this->execution->prepare($request->user(), $application), 201);
    }

    public function review(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application);

        $data = $request->validate([
            'field_mapping' => ['nullable', 'array'],
            'manual_notes' => ['nullable', 'string', 'max:4000'],
            'manual_actions_required' => ['nullable', 'array'],
            'manual_actions_required.*' => ['string', 'max:300'],
        ]);

        return response()->json($this->execution->review($request->user(), $application, $data));
    }

    public function confirm(Request $request, Application $application): JsonResponse
    {
        $this->authorizeOwnership($request, $application);

        $data = $request->validate([
            // Must be explicitly true for any confirmation outcome to be recorded.
            'explicit_user_confirmation' => ['required', 'boolean'],
            'outcome' => ['required', 'string', 'in:submitted,failed,awaiting_user_action,unknown'],
            // Evidence is user-provided (unverified). Required by service logic for submitted confirmations.
            'evidence' => ['nullable', 'string', 'max:4000'],
            'evidence_type' => ['nullable', 'string', 'max:60'],
            'error' => ['nullable', 'string', 'max:1000'],
        ]);

        return response()->json($this->execution->confirm($request->user(), $application, $data));
    }

    private function authorizeOwnership(Request $request, Application $application): void
    {
        abort_if($request->user()->id !== $application->user_id, 403, 'Forbidden.');
    }
}